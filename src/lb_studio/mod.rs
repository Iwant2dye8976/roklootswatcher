pub mod assets;
pub mod bundle;
pub mod repack;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::imageops::FilterType;
use image::{GenericImage, Rgba, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use self::assets::{
    encode_png_fast, extract_serialized_bytes, inspect_serialized_bytes, save_png_fast,
};
use self::bundle::{find_bundle_starts, try_parse_bundle};
use self::repack::repack_lb_with_images;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbTextureMeta {
    pub path_id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
    pub sprite_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbSpriteMeta {
    pub path_id: String,
    pub name: String,
    pub texture_path_id: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbBundleSummary {
    pub file_path: String,
    pub file_name: String,
    pub engine_version: String,
    pub textures: Vec<LbTextureMeta>,
    pub sprites: Vec<LbSpriteMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbStagedPreview {
    pub id: String,
    pub texture_path_id: String,
    pub custom_width: u32,
    pub custom_height: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub preview_data_url: String,
    pub updated_atlas_data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbRepackResult {
    pub replaced_count: usize,
    pub bytes_written: usize,
    pub out_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbFileEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbBatchProgress {
    pub completed: usize,
    pub total: usize,
    pub current_file: String,
    pub pngs_saved: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbBatchResult {
    pub files_processed: usize,
    pub pngs_saved: usize,
    pub out_dir: String,
}

#[derive(Clone)]
pub(crate) struct StagedSprite {
    pub texture_path_id: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub image: RgbaImage,
}

#[derive(Default)]
pub struct LoadedBundle {
    pub(crate) file_path: Option<PathBuf>,
    pub(crate) original_textures: HashMap<String, RgbaImage>,
    pub(crate) sprites: Vec<LbSpriteMeta>,
    pub(crate) staged_sprites: HashMap<String, StagedSprite>,
    pub(crate) staged_textures: HashMap<String, RgbaImage>,
}

pub fn to_data_url(img: &RgbaImage) -> Result<String, String> {
    let png = encode_png_fast(img)?;
    Ok(format!("data:image/png;base64,{}", B64.encode(png)))
}

pub fn fit_image(src: &RgbaImage, tw: u32, th: u32, fit_mode: &str) -> Result<RgbaImage, String> {
    let (sw, sh) = src.dimensions();
    if sw == tw && sh == th {
        return Ok(src.clone());
    }
    if sw == 0 || sh == 0 || tw == 0 || th == 0 {
        return Err("Image dimensions must be non-zero".to_string());
    }
    match fit_mode {
        "strict" => Err(format!(
            "Strict size mismatch: custom image is {sw}x{sh}, target is {tw}x{th}. Switch fit mode to Stretch, Contain, or Cover."
        )),
        "stretch" => Ok(image::imageops::resize(src, tw, th, FilterType::Lanczos3)),
        "contain" => {
            let scale = (tw as f32 / sw as f32).min(th as f32 / sh as f32);
            let nw = ((sw as f32 * scale).round() as u32).max(1);
            let nh = ((sh as f32 * scale).round() as u32).max(1);
            let resized = image::imageops::resize(src, nw, nh, FilterType::Lanczos3);
            let mut canvas = RgbaImage::from_pixel(tw, th, Rgba([0, 0, 0, 0]));
            let ox = (tw.saturating_sub(nw)) / 2;
            let oy = (th.saturating_sub(nh)) / 2;
            let _ = canvas.copy_from(&resized, ox, oy);
            Ok(canvas)
        }
        "cover" => {
            let scale = (tw as f32 / sw as f32).max(th as f32 / sh as f32);
            let nw = ((sw as f32 * scale).round() as u32).max(tw);
            let nh = ((sh as f32 * scale).round() as u32).max(th);
            let resized = image::imageops::resize(src, nw, nh, FilterType::Lanczos3);
            let cx = (nw - tw) / 2;
            let cy = (nh - th) / 2;
            Ok(image::imageops::crop_imm(&resized, cx, cy, tw, th).to_image())
        }
        _ => Err(format!("Unknown fit mode: {fit_mode}")),
    }
}

pub(crate) fn build_composited_texture(
    bundle: &LoadedBundle,
    texture_id: &str,
) -> Result<RgbaImage, String> {
    let mut base = if let Some(tex) = bundle.staged_textures.get(texture_id) {
        tex.clone()
    } else {
        bundle
            .original_textures
            .get(texture_id)
            .ok_or_else(|| format!("Texture {texture_id} not found"))?
            .clone()
    };

    for st in bundle.staged_sprites.values() {
        if st.texture_path_id == texture_id {
            let transparent = Rgba([0, 0, 0, 0]);
            for py in 0..st.height {
                for px in 0..st.width {
                    if st.x + px < base.width() && st.y + py < base.height() {
                        base.put_pixel(st.x + px, st.y + py, transparent);
                    }
                }
            }
            let _ = base.copy_from(&st.image, st.x, st.y);
        }
    }
    Ok(base)
}

pub fn open_lb_file_impl(
    path: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbBundleSummary, String> {
    let p = PathBuf::from(path);
    let buf = fs::read(&p).map_err(|e| format!("Failed to read {}: {e}", p.display()))?;
    let starts = find_bundle_starts(&buf);
    if starts.is_empty() {
        return Err("No UnityFS magic found in this file.".to_string());
    }

    let mut engine_version = String::new();
    let mut original_textures = HashMap::new();
    let mut texture_metas = Vec::new();
    let mut sprite_metas = Vec::new();

    for start in starts {
        let Some(bundle) = try_parse_bundle(&buf, start) else {
            continue;
        };
        if bundle.nodes.is_empty() {
            continue;
        }
        if engine_version.is_empty() {
            engine_version = bundle.header.engine_version.clone();
        }

        let mut serialized_nodes = Vec::new();
        let mut res_map = HashMap::new();
        for node in &bundle.nodes {
            let s = node.offset.max(0) as usize;
            let e = s.saturating_add(node.size.max(0) as usize);
            let Some(slice) = bundle.decompressed_data.get(s..e) else {
                continue;
            };
            if node.path.ends_with(".resS") || node.path.ends_with(".resource") {
                let fname = Path::new(&node.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| node.path.clone());
                res_map.insert(fname, slice);
            } else {
                serialized_nodes.push((node.path.as_str(), slice));
            }
        }

        let parsed_nodes = serialized_nodes
            .par_iter()
            .map(|&(name, slice)| {
                inspect_serialized_bytes(slice, name, &res_map, &bundle.header.engine_version)
            })
            .collect::<Result<Vec<_>, String>>()?;

        let mut sprite_counts: HashMap<i64, usize> = HashMap::new();
        let mut all_textures = Vec::new();
        for (textures, sprites) in parsed_nodes {
            for sp in &sprites {
                *sprite_counts.entry(sp.texture_path_id).or_insert(0) += 1;
                sprite_metas.push(LbSpriteMeta {
                    path_id: sp.path_id.to_string(),
                    name: sp.name.clone(),
                    texture_path_id: sp.texture_path_id.to_string(),
                    x: sp.x,
                    y: sp.y,
                    width: sp.width,
                    height: sp.height,
                });
            }
            all_textures.extend(textures);
        }

        let encoded = all_textures
            .into_par_iter()
            .map(|tex| {
                let data_url = to_data_url(&tex.image)?;
                Ok((tex, data_url))
            })
            .collect::<Result<Vec<_>, String>>()?;

        for (tex, data_url) in encoded {
            let tid = tex.path_id.to_string();
            let sprite_count = *sprite_counts.get(&tex.path_id).unwrap_or(&0);
            texture_metas.push(LbTextureMeta {
                path_id: tid.clone(),
                name: tex.name,
                width: tex.image.width(),
                height: tex.image.height(),
                data_url,
                sprite_count,
            });
            original_textures.insert(tid, tex.image);
        }
    }

    if texture_metas.is_empty() {
        return Err("Parsed bundle, but found no Texture2D assets.".to_string());
    }

    let file_name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());

    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    *guard = LoadedBundle {
        file_path: Some(p),
        original_textures,
        sprites: sprite_metas.clone(),
        staged_sprites: HashMap::new(),
        staged_textures: HashMap::new(),
    };

    Ok(LbBundleSummary {
        file_path: path.to_string(),
        file_name,
        engine_version,
        textures: texture_metas,
        sprites: sprite_metas,
    })
}

pub fn stage_sprite_replacement_impl(
    sprite_id: &str,
    custom_image_path: &str,
    fit_mode: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbStagedPreview, String> {
    let custom = image::open(custom_image_path)
        .map_err(|e| format!("Failed to open {custom_image_path}: {e}"))?
        .to_rgba8();
    let (cw, ch) = custom.dimensions();

    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let spr = guard
        .sprites
        .iter()
        .find(|s| s.path_id == sprite_id)
        .ok_or_else(|| format!("Sprite {sprite_id} not found"))?
        .clone();

    let fitted = fit_image(&custom, spr.width, spr.height, fit_mode)?;
    let preview_data_url = to_data_url(&fitted)?;

    guard.staged_sprites.insert(
        sprite_id.to_string(),
        StagedSprite {
            texture_path_id: spr.texture_path_id.clone(),
            x: spr.x,
            y: spr.y,
            width: spr.width,
            height: spr.height,
            image: fitted,
        },
    );

    let updated_atlas = build_composited_texture(&guard, &spr.texture_path_id)?;
    let updated_atlas_data_url = to_data_url(&updated_atlas)?;

    Ok(LbStagedPreview {
        id: sprite_id.to_string(),
        texture_path_id: spr.texture_path_id,
        custom_width: cw,
        custom_height: ch,
        target_width: spr.width,
        target_height: spr.height,
        preview_data_url,
        updated_atlas_data_url,
    })
}

pub fn stage_texture_replacement_impl(
    texture_id: &str,
    custom_image_path: &str,
    fit_mode: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbStagedPreview, String> {
    let custom = image::open(custom_image_path)
        .map_err(|e| format!("Failed to open {custom_image_path}: {e}"))?
        .to_rgba8();
    let (cw, ch) = custom.dimensions();

    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let (tw, th) = guard
        .original_textures
        .get(texture_id)
        .ok_or_else(|| format!("Texture {texture_id} not found"))?
        .dimensions();

    let fitted = fit_image(&custom, tw, th, fit_mode)?;
    let preview_data_url = to_data_url(&fitted)?;

    guard.staged_textures.insert(texture_id.to_string(), fitted);
    let updated_atlas = build_composited_texture(&guard, texture_id)?;
    let updated_atlas_data_url = to_data_url(&updated_atlas)?;

    Ok(LbStagedPreview {
        id: texture_id.to_string(),
        texture_path_id: texture_id.to_string(),
        custom_width: cw,
        custom_height: ch,
        target_width: tw,
        target_height: th,
        preview_data_url,
        updated_atlas_data_url,
    })
}

pub fn stage_delete_sprite_impl(
    sprite_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbStagedPreview, String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let spr = guard
        .sprites
        .iter()
        .find(|s| s.path_id == sprite_id)
        .ok_or_else(|| format!("Sprite {sprite_id} not found"))?
        .clone();

    let empty = RgbaImage::from_pixel(spr.width, spr.height, Rgba([0, 0, 0, 0]));
    let preview_data_url = to_data_url(&empty)?;

    guard.staged_sprites.insert(
        sprite_id.to_string(),
        StagedSprite {
            texture_path_id: spr.texture_path_id.clone(),
            x: spr.x,
            y: spr.y,
            width: spr.width,
            height: spr.height,
            image: empty,
        },
    );

    let updated_atlas = build_composited_texture(&guard, &spr.texture_path_id)?;
    let updated_atlas_data_url = to_data_url(&updated_atlas)?;

    Ok(LbStagedPreview {
        id: sprite_id.to_string(),
        texture_path_id: spr.texture_path_id,
        custom_width: 0,
        custom_height: 0,
        target_width: spr.width,
        target_height: spr.height,
        preview_data_url,
        updated_atlas_data_url,
    })
}

pub fn revert_staged_impl(
    id: &str,
    texture_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<String, String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    guard.staged_sprites.remove(id);
    guard.staged_textures.remove(id);
    let updated = build_composited_texture(&guard, texture_id)?;
    to_data_url(&updated)
}

pub fn export_png_impl(
    kind: &str,
    id: &str,
    out_path: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<(), String> {
    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let out = Path::new(out_path);
    if kind == "texture" {
        let img = build_composited_texture(&guard, id)?;
        if !save_png_fast(&img, out) {
            return Err(format!("Failed to write {}", out.display()));
        }
        return Ok(());
    }
    let spr = guard
        .sprites
        .iter()
        .find(|s| s.path_id == id)
        .ok_or_else(|| format!("Sprite {id} not found"))?;
    let atlas = build_composited_texture(&guard, &spr.texture_path_id)?;
    let cropped = image::imageops::crop_imm(&atlas, spr.x, spr.y, spr.width, spr.height).to_image();
    if !save_png_fast(&cropped, out) {
        return Err(format!("Failed to write {}", out.display()));
    }
    Ok(())
}

pub fn has_lb_backup_impl(path: &str) -> bool {
    PathBuf::from(format!("{path}.bak")).exists()
}

pub fn restore_lb_backup_impl(path: &str) -> Result<String, String> {
    let bak = PathBuf::from(format!("{path}.bak"));
    if !bak.exists() {
        return Err(format!("No backup found at {}", bak.display()));
    }
    fs::copy(&bak, path).map_err(|e| format!("Failed to restore backup: {e}"))?;
    Ok(format!("Restored {} from {}", path, bak.display()))
}

pub fn repack_lb_impl(
    out_path: &str,
    backup: bool,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbRepackResult, String> {
    let (input_lb, replacements) = {
        let guard = bundle_state.lock().map_err(|e| e.to_string())?;
        let input_lb = guard
            .file_path
            .as_ref()
            .ok_or_else(|| "No .lb file is currently loaded.".to_string())?
            .clone();

        let mut affected_textures: Vec<String> = guard.staged_textures.keys().cloned().collect();
        for st in guard.staged_sprites.values() {
            if !affected_textures.contains(&st.texture_path_id) {
                affected_textures.push(st.texture_path_id.clone());
            }
        }
        if affected_textures.is_empty() {
            return Err("No staged replacements to repack.".to_string());
        }

        let mut replacements: HashMap<i64, RgbaImage> = HashMap::new();
        for tid in affected_textures {
            let id = tid.parse::<i64>().map_err(|e| e.to_string())?;
            let composited = build_composited_texture(&guard, &tid)?;
            replacements.insert(id, composited);
        }
        (input_lb, replacements)
    };

    if backup {
        let bak_path = PathBuf::from(format!("{}.bak", input_lb.display()));
        if !bak_path.exists() {
            fs::copy(&input_lb, &bak_path)
                .map_err(|e| format!("Failed to create backup {}: {e}", bak_path.display()))?;
        }
    }

    let (replaced_count, bytes_written) =
        repack_lb_with_images(&input_lb, Path::new(out_path), &replacements)?;

    Ok(LbRepackResult {
        replaced_count,
        bytes_written,
        out_path: out_path.to_string(),
    })
}

pub fn scan_lb_folder_impl(folder: &str) -> Result<Vec<LbFileEntry>, String> {
    let root = Path::new(folder);
    if !root.is_dir() {
        return Err(format!("Not a directory: {folder}"));
    }
    let mut entries: Vec<LbFileEntry> = WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("lb"))
                .unwrap_or(false)
        })
        .map(|e| {
            let size_bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
            LbFileEntry {
                path: e.path().display().to_string(),
                name: e.file_name().to_string_lossy().into_owned(),
                size_bytes,
            }
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

pub fn batch_extract_impl<F>(
    files: Vec<String>,
    out_dir: String,
    jobs: usize,
    clean_raw: bool,
    on_progress: F,
) -> Result<LbBatchResult, String>
where
    F: Fn(LbBatchProgress) + Send + Sync,
{
    let out_root = PathBuf::from(&out_dir);
    fs::create_dir_all(&out_root).map_err(|e| e.to_string())?;

    let total = files.len();
    let completed = AtomicUsize::new(0);
    let pngs_total = AtomicUsize::new(0);

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.max(1))
        .build()
        .map_err(|e| e.to_string())?;

    let saved_total = pool.install(|| {
        files.par_iter().for_each(|file_str| {
            let p = Path::new(file_str);
            let mut saved_count = 0usize;
            if let Ok(buf) = fs::read(p) {
                let label = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "bundle".to_string());
                for start in find_bundle_starts(&buf) {
                    let Some(bundle) = try_parse_bundle(&buf, start) else {
                        continue;
                    };
                    if bundle.nodes.is_empty() {
                        continue;
                    }
                    let bundle_dir = out_root.join(&label).join(format!("at_0x{start:X}"));
                    if !clean_raw {
                        let _ = fs::create_dir_all(&bundle_dir);
                    }
                    let mut serialized_nodes = Vec::new();
                    let mut res_map = HashMap::new();
                    for node in &bundle.nodes {
                        let s = node.offset.max(0) as usize;
                        let e = s.saturating_add(node.size.max(0) as usize);
                        let Some(slice) = bundle.decompressed_data.get(s..e) else {
                            continue;
                        };
                        if !clean_raw {
                            let safe = assets::sanitize_filename(&node.path.replace(['/', '\\'], "_"));
                            let _ = fs::write(bundle_dir.join(&safe), slice);
                        }
                        if node.path.ends_with(".resS") || node.path.ends_with(".resource") {
                            let fname = Path::new(&node.path)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| node.path.clone());
                            res_map.insert(fname, slice);
                        } else {
                            serialized_nodes.push((node.path.as_str(), slice));
                        }
                    }
                    for (name, data) in serialized_nodes {
                        let saved = extract_serialized_bytes(
                            data,
                            name,
                            &res_map,
                            &out_root,
                            &bundle.header.engine_version,
                        );
                        saved_count += saved.len();
                    }
                }
            }
            let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
            let total_pngs = pngs_total.fetch_add(saved_count, Ordering::SeqCst) + saved_count;
            on_progress(LbBatchProgress {
                completed: done,
                total,
                current_file: p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| file_str.clone()),
                pngs_saved: total_pngs,
            });
        });
        pngs_total.load(Ordering::SeqCst)
    });

    Ok(LbBatchResult {
        files_processed: total,
        pngs_saved: saved_total,
        out_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use self::assets::sanitize_filename;
    use self::bundle::{BundleHeader, UNITYFS_MAGIC};
    use self::repack::build_unityfs_bundle;

    fn make_rgba_image(w: u32, h: u32, color: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_pixel(w, h, color)
    }

    /// Build a minimal Unity SerializedFile v17 containing a single RGBA32 Texture2D.
    fn build_minimal_serialized_texture(path_id: i64, name: &str, img: &RgbaImage) -> Vec<u8> {
        // Construct Texture2D object data matching encode_rgba32_from_image layout
        let mut name_buf = Vec::new();
        name_buf.extend_from_slice(&(name.len() as i32).to_le_bytes());
        name_buf.extend_from_slice(name.as_bytes());
        while name_buf.len() % 4 != 0 {
            name_buf.push(0);
        }
        let tex_obj = repack::encode_rgba32_from_image(&name_buf, img).unwrap();

        let unity_ver = b"2022.3.10f1\0";
        let mut meta = Vec::new();
        // header placeholder (20 bytes for v17)
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes()); // target platform
        meta.push(0); // enable_type_tree = false
        meta.extend_from_slice(&1i32.to_le_bytes()); // type_count = 1
        meta.extend_from_slice(&28i32.to_le_bytes()); // class_id = Texture2D
        meta.push(0); // is_stripped
        meta.extend_from_slice(&0u16.to_le_bytes()); // script_type_index
        meta.extend_from_slice(&[0u8; 16]); // old_type_hash

        // object_count = 1
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&path_id.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes()); // byte_start = 0
        meta.extend_from_slice(&(tex_obj.len() as u32).to_le_bytes()); // byte_size
        meta.extend_from_slice(&0i32.to_le_bytes()); // type_id = 0

        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        let mut full = meta;
        full.extend_from_slice(&tex_obj);
        let file_size = full.len() as u32;

        full[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        full[4..8].copy_from_slice(&file_size.to_be_bytes());
        full[8..12].copy_from_slice(&17u32.to_be_bytes()); // version 17
        full[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());
        full[16] = 0; // little-endian object data
        full
    }

    #[test]
    fn test_fit_image_modes() {
        let src = make_rgba_image(10, 20, Rgba([255, 0, 0, 255]));
        // Exact match works even in strict
        let exact = fit_image(&src, 10, 20, "strict").unwrap();
        assert_eq!(exact.dimensions(), (10, 20));

        // Strict mismatch returns error
        assert!(fit_image(&src, 20, 20, "strict").is_err());

        // Stretch, contain, cover produce target dimensions
        assert_eq!(fit_image(&src, 32, 16, "stretch").unwrap().dimensions(), (32, 16));
        assert_eq!(fit_image(&src, 32, 16, "contain").unwrap().dimensions(), (32, 16));
        assert_eq!(fit_image(&src, 32, 16, "cover").unwrap().dimensions(), (32, 16));

        // Unknown fit mode errors
        assert!(fit_image(&src, 32, 16, "bogus").is_err());
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("hero:icon/1*?.png"), "hero_icon_1__.png");
        assert_eq!(sanitize_filename("   "), "unnamed");
    }

    #[test]
    fn test_find_bundle_starts_prefers_non_zero() {
        let mut data = vec![0u8; 32];
        data[0..8].copy_from_slice(UNITYFS_MAGIC);
        data[16..24].copy_from_slice(UNITYFS_MAGIC);
        assert_eq!(find_bundle_starts(&data), vec![16]);

        let mut at_zero = vec![0u8; 16];
        at_zero[0..8].copy_from_slice(UNITYFS_MAGIC);
        assert_eq!(find_bundle_starts(&at_zero), vec![0]);
    }

    #[test]
    fn test_composited_texture_and_revert() {
        let mut bundle = LoadedBundle::default();
        let orig = make_rgba_image(16, 16, Rgba([10, 20, 30, 255]));
        bundle.original_textures.insert("100".to_string(), orig);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "200".to_string(),
            name: "icon".to_string(),
            texture_path_id: "100".to_string(),
            x: 2,
            y: 3,
            width: 4,
            height: 4,
        });
        bundle.staged_sprites.insert(
            "200".to_string(),
            StagedSprite {
                texture_path_id: "100".to_string(),
                x: 2,
                y: 3,
                width: 4,
                height: 4,
                image: make_rgba_image(4, 4, Rgba([200, 100, 50, 255])),
            },
        );
        let composited = build_composited_texture(&bundle, "100").unwrap();
        assert_eq!(*composited.get_pixel(0, 0), Rgba([10, 20, 30, 255]));
        assert_eq!(*composited.get_pixel(2, 3), Rgba([200, 100, 50, 255]));

        let state = Mutex::new(bundle);
        let reverted_url = revert_staged_impl("200", "100", &state).unwrap();
        assert!(reverted_url.starts_with("data:image/png;base64,"));
        let guard = state.lock().unwrap();
        let clean = build_composited_texture(&guard, "100").unwrap();
        assert_eq!(*clean.get_pixel(2, 3), Rgba([10, 20, 30, 255]));
    }

    #[test]
    fn test_unityfs_bundle_open_stage_repack_and_batch_roundtrip() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        let img = make_rgba_image(8, 8, Rgba([12, 34, 56, 255]));
        let sf_bytes = build_minimal_serialized_texture(42, "atlas_test", &img);

        let header = BundleHeader {
            format: 6,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x42,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&header, &[("CAB-test".to_string(), 4, sf_bytes)]);
        let lb_path = tmp_dir.join("test_bundle.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        // Test scan_lb_folder_impl
        let scanned = scan_lb_folder_impl(tmp_dir.to_str().unwrap()).unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].name, "test_bundle.lb");

        // Test open_lb_file_impl
        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 1);
        assert_eq!(summary.textures[0].path_id, "42");
        assert_eq!(summary.textures[0].name, "atlas_test");
        assert_eq!(summary.textures[0].width, 8);
        assert_eq!(summary.textures[0].height, 8);

        // Stage a replacement PNG and repack
        let custom_png = tmp_dir.join("replacement.png");
        let new_img = make_rgba_image(8, 8, Rgba([250, 200, 100, 255]));
        new_img.save(&custom_png).unwrap();

        let preview = stage_texture_replacement_impl(
            "42",
            custom_png.to_str().unwrap(),
            "strict",
            &state,
        )
        .unwrap();
        assert_eq!(preview.target_width, 8);

        let repacked_path = tmp_dir.join("repacked.lb");
        let repack_res = repack_lb_impl(repacked_path.to_str().unwrap(), true, &state).unwrap();
        assert_eq!(repack_res.replaced_count, 1);
        assert!(has_lb_backup_impl(lb_path.to_str().unwrap()));

        // Re-open repacked bundle and verify pixel color changed
        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(repacked_path.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.textures.len(), 1);
        let guard2 = state2.lock().unwrap();
        let reloaded_tex = guard2.original_textures.get("42").unwrap();
        assert_eq!(*reloaded_tex.get_pixel(0, 0), Rgba([250, 200, 100, 255]));

        // Test batch extract
        let extract_dir = tmp_dir.join("out_pngs");
        let batch_res = batch_extract_impl(
            vec![repacked_path.to_string_lossy().to_string()],
            extract_dir.to_string_lossy().to_string(),
            2,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(batch_res.files_processed, 1);
        assert_eq!(batch_res.pngs_saved, 1);
        assert!(extract_dir.join("atlas_test_42.png").exists());

        // Test restore backup
        let msg = restore_lb_backup_impl(lb_path.to_str().unwrap()).unwrap();
        assert!(msg.contains("Restored"));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_repack_rejects_malformed_and_legacy_unity_versions_without_panic() {
        let img = make_rgba_image(4, 4, Rgba([1, 2, 3, 255]));
        let mut map = HashMap::new();
        map.insert(1, img.clone());

        // Truncated SerializedFile must return Err, never panic
        assert!(repack::patch_serialized_file_with_images(&[0u8; 64], &map, "2022.3.10f1").is_err());
        assert!(repack::encode_rgba32_from_image(&[255, 255, 255, 255], &img).is_err());

        // Legacy Unity < 2022.2 must return Err rather than emitting a 2022.2+ header
        let sf = build_minimal_serialized_texture(1, "legacy", &img);
        let mut legacy_sf = sf.clone();
        // Overwrite "2022.3.10f1" at offset 20 with "2019.4.28f1" (same length)
        legacy_sf[20..31].copy_from_slice(b"2019.4.28f1");
        let err = repack::patch_serialized_file_with_images(&legacy_sf, &map, "2019.4.28f1")
            .unwrap_err();
        assert!(err.contains("2022.2+"));
    }

    #[test]
    fn test_save_png_if_absent_does_not_overwrite_existing() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_race_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out = tmp_dir.join("dup.png");

        let img1 = make_rgba_image(4, 4, Rgba([10, 20, 30, 255]));
        let img2 = make_rgba_image(4, 4, Rgba([200, 10, 10, 255]));
        assert!(assets::save_png_if_absent(&img1, &out));
        assert!(!assets::save_png_if_absent(&img2, &out));

        let loaded = image::open(&out).unwrap().to_rgba8();
        assert_eq!(*loaded.get_pixel(0, 0), Rgba([10, 20, 30, 255]));
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_bench_lb_studio_open_and_batch_extract() {
        use std::time::Instant;
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_perf_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        // Build a 4-texture 512x512 gradient bundle (non-uniform pixels so PNG compression works realistically)
        let mut grad = RgbaImage::new(512, 512);
        for (x, y, px) in grad.enumerate_pixels_mut() {
            *px = Rgba([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8, 255]);
        }

        let mut nodes = Vec::new();
        for i in 0..4i64 {
            let sf = build_minimal_serialized_texture(100 + i, &format!("atlas_{i}"), &grad);
            nodes.push((format!("CAB-tex-{i}"), 4u32, sf));
        }
        let header = BundleHeader {
            format: 6,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x42,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&header, &nodes);
        let lb_path = tmp_dir.join("multi_atlas.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let t0 = Instant::now();
        for _ in 0..3 {
            let state = Mutex::new(LoadedBundle::default());
            let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
            assert_eq!(summary.textures.len(), 4);
        }
        println!("\n[BENCH-REL] lb_open_file (4x 512x512 textures): {:?}", t0.elapsed() / 3);

        let out_dir = tmp_dir.join("batch_out");
        let t1 = Instant::now();
        let res = batch_extract_impl(
            vec![lb_path.to_string_lossy().to_string()],
            out_dir.to_string_lossy().to_string(),
            4,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(res.pngs_saved, 4);
        println!("[BENCH-REL] lb_batch_extract (4x 512x512 textures): {:?}", t1.elapsed());

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
