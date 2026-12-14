pub mod assets;
pub mod bundle;
pub mod repack;
pub mod skel;

use std::collections::{HashMap, HashSet};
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
    crop_sprite_rgba, detect_alpha_islands, encode_png_fast, extract_serialized_bytes,
    generate_grid_rects, inspect_materials_bytes, inspect_serialized_bytes,
    inspect_text_assets_bytes, save_png_fast, DecodedMaterial, DecodedMesh, DecodedTextAsset,
};
use self::bundle::{find_bundle_starts, try_parse_bundle};
use self::repack::repack_lb_with_edits;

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
pub struct LbMeshMeta {
    pub path_id: String,
    pub name: String,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub sub_mesh_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbMeshData {
    pub path_id: String,
    pub name: String,
    pub vertices: Vec<f32>,
    pub normals: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbMaterialProp {
    pub name: String,
    pub kind: String,
    pub offset: usize,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbMaterialMeta {
    pub path_id: String,
    pub name: String,
    #[serde(default)]
    pub texture_path_id: Option<String>,
    pub props: Vec<LbMaterialProp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbTextAssetMeta {
    pub path_id: String,
    pub name: String,
    pub size_bytes: usize,
    pub is_text: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbTextAssetContent {
    pub path_id: String,
    pub name: String,
    pub size_bytes: usize,
    pub is_text: bool,
    pub text: Option<String>,
    pub hex_preview: String,
    #[serde(default)]
    pub skel: Option<skel::SkelSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LbBundleSummary {
    pub file_path: String,
    pub file_name: String,
    pub engine_version: String,
    pub textures: Vec<LbTextureMeta>,
    pub sprites: Vec<LbSpriteMeta>,
    #[serde(default)]
    pub meshes: Vec<LbMeshMeta>,
    #[serde(default)]
    pub materials: Vec<LbMaterialMeta>,
    #[serde(default)]
    pub text_assets: Vec<LbTextAssetMeta>,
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
    pub(crate) sprite_masks: HashMap<String, Vec<[(f32, f32); 3]>>,
    pub(crate) staged_sprites: HashMap<String, StagedSprite>,
    pub(crate) staged_textures: HashMap<String, RgbaImage>,
    pub(crate) meshes: HashMap<String, DecodedMesh>,
    pub(crate) deleted_meshes: HashSet<String>,
    pub(crate) materials: HashMap<String, DecodedMaterial>,
    pub(crate) staged_byte_patches: HashMap<i64, Vec<(usize, Vec<u8>)>>,
    pub(crate) text_assets: HashMap<String, DecodedTextAsset>,
    pub(crate) staged_text_assets: HashMap<i64, Vec<u8>>,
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
        "replace" => Err(
            "Complete Replace (New Size) is only supported for full Texture2D, not atlas sprites."
                .to_string(),
        ),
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
    let mut seen_sprites = HashSet::new();
    let mut sprite_masks: HashMap<String, Vec<[(f32, f32); 3]>> = HashMap::new();
    let mut mesh_metas = Vec::new();
    let mut loaded_meshes = HashMap::new();
    let mut material_metas = Vec::new();
    let mut loaded_materials = HashMap::new();
    let mut text_asset_metas = Vec::new();
    let mut loaded_text_assets = HashMap::new();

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
                let assets =
                    inspect_serialized_bytes(slice, name, &res_map, &bundle.header.engine_version)?;
                let mats = inspect_materials_bytes(slice, &bundle.header.engine_version);
                let texts = inspect_text_assets_bytes(slice, &bundle.header.engine_version);
                Ok((assets, mats, texts))
            })
            .collect::<Result<Vec<_>, String>>()?;

        let mut sprite_counts: HashMap<i64, usize> = HashMap::new();
        let mut all_textures = Vec::new();
        for ((textures, sprites, meshes), mats, texts) in parsed_nodes {
            for ta in texts {
                let tid = ta.path_id.to_string();
                if let std::collections::hash_map::Entry::Vacant(e) = loaded_text_assets.entry(tid) {
                    text_asset_metas.push(LbTextAssetMeta {
                        path_id: e.key().clone(),
                        name: ta.name.clone(),
                        size_bytes: ta.bytes.len(),
                        is_text: ta.is_text,
                    });
                    e.insert(ta);
                }
            }
            for mat in mats {
                let mid = mat.path_id.to_string();
                if let std::collections::hash_map::Entry::Vacant(e) = loaded_materials.entry(mid) {
                    material_metas.push(LbMaterialMeta {
                        path_id: e.key().clone(),
                        name: mat.name.clone(),
                        texture_path_id: mat.texture_path_id.clone(),
                        props: mat
                            .props
                            .iter()
                            .map(|p| LbMaterialProp {
                                name: p.name.clone(),
                                kind: p.kind.clone(),
                                offset: p.offset,
                                values: p.values.clone(),
                            })
                            .collect(),
                    });
                    e.insert(mat);
                }
            }
            for sp in sprites {
                if seen_sprites.insert(sp.path_id) {
                    *sprite_counts.entry(sp.texture_path_id).or_insert(0) += 1;
                    let pid = sp.path_id.to_string();
                    if let Some(tris) = sp.mesh_triangles {
                        sprite_masks.insert(pid.clone(), tris);
                    }
                    sprite_metas.push(LbSpriteMeta {
                        path_id: pid,
                        name: sp.name,
                        texture_path_id: sp.texture_path_id.to_string(),
                        x: sp.x,
                        y: sp.y,
                        width: sp.width,
                        height: sp.height,
                    });
                }
            }
            for mesh in meshes {
                let mid = mesh.path_id.to_string();
                if let std::collections::hash_map::Entry::Vacant(e) = loaded_meshes.entry(mid) {
                    mesh_metas.push(LbMeshMeta {
                        path_id: e.key().clone(),
                        name: mesh.name.clone(),
                        vertex_count: mesh.vertices.len() / 3,
                        triangle_count: mesh.indices.len() / 3,
                        sub_mesh_count: mesh.sub_mesh_count,
                    });
                    e.insert(mesh);
                }
            }
            all_textures.extend(textures);
        }

        for tex in all_textures {
            let tid = tex.path_id.to_string();
            if let std::collections::hash_map::Entry::Vacant(e) = original_textures.entry(tid) {
                let mut sprite_count = *sprite_counts.get(&tex.path_id).unwrap_or(&0);
                if sprite_count == 0 {
                    let islands = detect_alpha_islands(&tex.image, 8, 16, 256);
                    if islands.len() >= 2 {
                        sprite_count = islands.len();
                        let tid_str = e.key().clone();
                        for (idx, (ix, iy, iw, ih)) in islands.into_iter().enumerate() {
                            sprite_metas.push(LbSpriteMeta {
                                path_id: format!("virt:{tid_str}:{}", idx + 1),
                                name: format!("{}_{:02}", tex.name, idx + 1),
                                texture_path_id: tid_str.clone(),
                                x: ix,
                                y: iy,
                                width: iw,
                                height: ih,
                            });
                        }
                    }
                }
                texture_metas.push(LbTextureMeta {
                    path_id: e.key().clone(),
                    name: tex.name,
                    width: tex.image.width(),
                    height: tex.image.height(),
                    data_url: String::new(),
                    sprite_count,
                });
                e.insert(tex.image);
            }
        }
    }

    if texture_metas.is_empty() && mesh_metas.is_empty() {
        return Err("Parsed bundle, but found no Texture2D or Mesh assets.".to_string());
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
        sprite_masks,
        staged_sprites: HashMap::new(),
        staged_textures: HashMap::new(),
        meshes: loaded_meshes,
        deleted_meshes: HashSet::new(),
        materials: loaded_materials,
        staged_byte_patches: HashMap::new(),
        text_assets: loaded_text_assets,
        staged_text_assets: HashMap::new(),
    };

    Ok(LbBundleSummary {
        file_path: path.to_string(),
        file_name,
        engine_version,
        textures: texture_metas,
        sprites: sprite_metas,
        meshes: mesh_metas,
        materials: material_metas,
        text_assets: text_asset_metas,
    })
}

pub fn close_lb_file_impl(bundle_state: &Mutex<LoadedBundle>) -> Result<(), String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    *guard = LoadedBundle::default();
    Ok(())
}

pub fn get_texture_data_url_impl(
    path_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<String, String> {
    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let has_staged = guard.staged_textures.contains_key(path_id)
        || guard.staged_sprites.values().any(|s| s.texture_path_id == path_id);
    if has_staged {
        let img = build_composited_texture(&guard, path_id)?;
        to_data_url(&img)
    } else {
        let img = guard
            .original_textures
            .get(path_id)
            .ok_or_else(|| format!("Texture {path_id} not found in loaded bundle."))?;
        to_data_url(img)
    }
}

pub fn get_mesh_data_impl(
    path_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbMeshData, String> {
    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let mesh = guard
        .meshes
        .get(path_id)
        .ok_or_else(|| format!("Mesh {path_id} not found in loaded bundle."))?;
    Ok(LbMeshData {
        path_id: path_id.to_string(),
        name: mesh.name.clone(),
        vertices: mesh.vertices.clone(),
        normals: mesh.normals.clone(),
        indices: mesh.indices.clone(),
    })
}

pub fn stage_delete_meshes_impl(
    path_ids: &[String],
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<Vec<String>, String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    for id in path_ids {
        if !guard.meshes.contains_key(id) {
            return Err(format!("Mesh {id} not found in loaded bundle."));
        }
        guard.deleted_meshes.insert(id.clone());
    }
    Ok(guard.deleted_meshes.iter().cloned().collect())
}

pub fn revert_deleted_meshes_impl(
    path_ids: &[String],
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<Vec<String>, String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    for id in path_ids {
        guard.deleted_meshes.remove(id);
    }
    Ok(guard.deleted_meshes.iter().cloned().collect())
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

    let (fitted, target_w, target_h) = if fit_mode == "replace" {
        if cw == 0 || ch == 0 {
            return Err("Image dimensions must be non-zero".to_string());
        }
        (custom, cw, ch)
    } else {
        (fit_image(&custom, tw, th, fit_mode)?, tw, th)
    };
    let preview_data_url = to_data_url(&fitted)?;

    guard.staged_textures.insert(texture_id.to_string(), fitted);
    let updated_atlas = build_composited_texture(&guard, texture_id)?;
    let updated_atlas_data_url = to_data_url(&updated_atlas)?;

    Ok(LbStagedPreview {
        id: texture_id.to_string(),
        texture_path_id: texture_id.to_string(),
        custom_width: cw,
        custom_height: ch,
        target_width: target_w,
        target_height: target_h,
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

pub fn slice_texture_virtual_sprites_impl(
    texture_id: &str,
    mode: &str,
    cols: u32,
    rows: u32,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<Vec<LbSpriteMeta>, String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let tex_img = build_composited_texture(&guard, texture_id)?;
    let tex_name = format!("tex_{texture_id}");
    let prefix = format!("virt:{texture_id}:");

    // Remove previous virtual sprites for this texture
    let removed_ids: Vec<String> = guard
        .sprites
        .iter()
        .filter(|s| s.texture_path_id == texture_id && s.path_id.starts_with(&prefix))
        .map(|s| s.path_id.clone())
        .collect();
    guard
        .sprites
        .retain(|s| !(s.texture_path_id == texture_id && s.path_id.starts_with(&prefix)));
    for rid in removed_ids {
        guard.staged_sprites.remove(&rid);
    }

    let rects = match mode {
        "islands" => detect_alpha_islands(&tex_img, 8, 16, 256),
        "grid" => generate_grid_rects(
            tex_img.width(),
            tex_img.height(),
            cols.clamp(1, 64),
            rows.clamp(1, 64),
        ),
        "clear" => Vec::new(),
        other => return Err(format!("Unknown slice mode: {other}")),
    };

    for (idx, (x, y, width, height)) in rects.into_iter().enumerate() {
        guard.sprites.push(LbSpriteMeta {
            path_id: format!("{prefix}{}", idx + 1),
            name: format!("{tex_name}_{:02}", idx + 1),
            texture_path_id: texture_id.to_string(),
            x,
            y,
            width,
            height,
        });
    }

    Ok(guard.sprites.clone())
}

pub fn rename_sprite_impl(
    sprite_id: &str,
    new_name: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbSpriteMeta, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("Sprite name cannot be empty.".to_string());
    }
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let spr = guard
        .sprites
        .iter_mut()
        .find(|s| s.path_id == sprite_id)
        .ok_or_else(|| format!("Sprite {sprite_id} not found"))?;
    spr.name = trimmed.to_string();
    Ok(spr.clone())
}

pub fn export_selected_sprites_impl(
    sprite_ids: &[String],
    out_dir: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<usize, String> {
    if sprite_ids.is_empty() {
        return Err("No sprites selected.".to_string());
    }
    let out_root = Path::new(out_dir);
    fs::create_dir_all(out_root)
        .map_err(|e| format!("Failed to create output folder {}: {e}", out_root.display()))?;

    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let mut atlas_cache: HashMap<String, RgbaImage> = HashMap::new();
    let mut saved = 0usize;

    for sid in sprite_ids {
        let Some(spr) = guard.sprites.iter().find(|s| &s.path_id == sid) else {
            continue;
        };
        if !atlas_cache.contains_key(&spr.texture_path_id) {
            let atlas = build_composited_texture(&guard, &spr.texture_path_id)?;
            atlas_cache.insert(spr.texture_path_id.clone(), atlas);
        }
        let atlas = &atlas_cache[&spr.texture_path_id];
        let mask = guard.sprite_masks.get(sid).map(|v| v.as_slice());
        let Some(cropped) = crop_sprite_rgba(atlas, spr.x, spr.y, spr.width, spr.height, mask) else {
            continue;
        };
        let safe_name = self::assets::sanitize_filename(&spr.name);
        let safe_id = self::assets::sanitize_filename(&spr.path_id);
        let out_path = out_root.join(format!("{safe_name}_{safe_id}.png"));
        if save_png_fast(&cropped, &out_path) {
            saved += 1;
        }
    }

    Ok(saved)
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
        let mut img = build_composited_texture(&guard, id)?;
        for px in img.pixels_mut() {
            if px[3] == 0 {
                *px = Rgba([0, 0, 0, 0]);
            }
        }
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
    let mask = guard.sprite_masks.get(id).map(|v| v.as_slice());
    let mut cropped = crop_sprite_rgba(&atlas, spr.x, spr.y, spr.width, spr.height, mask)
        .ok_or_else(|| format!("Failed to crop sprite {id}"))?;
    for px in cropped.pixels_mut() {
        if px[3] == 0 {
            *px = Rgba([0, 0, 0, 0]);
        }
    }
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

pub fn stage_material_prop_impl(
    path_id: &str,
    offset: usize,
    values: Vec<f32>,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<(), String> {
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let mat = guard
        .materials
        .get(path_id)
        .ok_or_else(|| format!("Material {path_id} not found"))?
        .clone();
    let prop = mat
        .props
        .iter()
        .find(|p| p.offset == offset)
        .ok_or_else(|| format!("Material property at offset {offset} not found"))?;
    if values.len() != prop.values.len() {
        return Err(format!(
            "Expected {} float(s), got {}",
            prop.values.len(),
            values.len()
        ));
    }
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        if mat.big_endian {
            bytes.extend_from_slice(&v.to_be_bytes());
        } else {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let patches = guard.staged_byte_patches.entry(id_num).or_default();
    if let Some(existing) = patches.iter_mut().find(|(o, _)| *o == offset) {
        existing.1 = bytes;
    } else {
        patches.push((offset, bytes));
    }
    Ok(())
}

pub fn revert_material_impl(
    path_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<(), String> {
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    guard.staged_byte_patches.remove(&id_num);
    Ok(())
}

pub fn get_text_asset_content_impl(
    path_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbTextAssetContent, String> {
    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let ta = guard
        .text_assets
        .get(path_id)
        .ok_or_else(|| format!("TextAsset {path_id} not found"))?;
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let active_bytes = guard
        .staged_text_assets
        .get(&id_num)
        .map(|v| v.as_slice())
        .unwrap_or(&ta.bytes);
    let text = if ta.is_text {
        String::from_utf8(active_bytes.to_vec()).ok()
    } else {
        None
    };
    let hex_preview: String = active_bytes
        .iter()
        .take(256)
        .enumerate()
        .map(|(i, b)| {
            if i > 0 && i % 16 == 0 {
                format!("\n{b:02X}")
            } else if i > 0 {
                format!(" {b:02X}")
            } else {
                format!("{b:02X}")
            }
        })
        .collect();
    let skel = if ta.name.to_ascii_lowercase().ends_with(".skel") {
        skel::parse_skel_summary(active_bytes)
    } else {
        None
    };
    Ok(LbTextAssetContent {
        path_id: path_id.to_string(),
        name: ta.name.clone(),
        size_bytes: active_bytes.len(),
        is_text: ta.is_text,
        text,
        hex_preview,
        skel,
    })
}

pub fn stage_skel_edits_impl(
    path_id: &str,
    edits: Vec<(usize, f32)>,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<usize, String> {
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let base_bytes = if let Some(staged) = guard.staged_text_assets.get(&id_num) {
        staged.clone()
    } else {
        guard
            .text_assets
            .get(path_id)
            .ok_or_else(|| format!("TextAsset {path_id} not found"))?
            .bytes
            .clone()
    };
    let updated = skel::apply_skel_edits(&base_bytes, &edits)?;
    let len = updated.len();
    guard.staged_text_assets.insert(id_num, updated);
    Ok(len)
}

pub fn stage_text_asset_impl(
    path_id: &str,
    text: String,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<usize, String> {
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    if !guard.text_assets.contains_key(path_id) {
        return Err(format!("TextAsset {path_id} not found"));
    }
    let bytes = text.into_bytes();
    let len = bytes.len();
    guard.staged_text_assets.insert(id_num, bytes);
    Ok(len)
}

pub fn stage_text_asset_file_impl(
    path_id: &str,
    file_path: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<usize, String> {
    let bytes = fs::read(file_path).map_err(|e| format!("Failed to read {file_path}: {e}"))?;
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    if !guard.text_assets.contains_key(path_id) {
        return Err(format!("TextAsset {path_id} not found"));
    }
    let len = bytes.len();
    guard.staged_text_assets.insert(id_num, bytes);
    Ok(len)
}

pub fn revert_text_asset_impl(
    path_id: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<(), String> {
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let mut guard = bundle_state.lock().map_err(|e| e.to_string())?;
    guard.staged_text_assets.remove(&id_num);
    Ok(())
}

pub fn export_text_asset_impl(
    path_id: &str,
    out_path: &str,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<(), String> {
    let guard = bundle_state.lock().map_err(|e| e.to_string())?;
    let ta = guard
        .text_assets
        .get(path_id)
        .ok_or_else(|| format!("TextAsset {path_id} not found"))?;
    let id_num = path_id.parse::<i64>().map_err(|e| e.to_string())?;
    let active_bytes = guard
        .staged_text_assets
        .get(&id_num)
        .map(|v| v.as_slice())
        .unwrap_or(&ta.bytes);
    fs::write(out_path, active_bytes)
        .map_err(|e| format!("Failed to write {out_path}: {e}"))
}

pub fn repack_lb_impl(
    out_path: &str,
    backup: bool,
    bundle_state: &Mutex<LoadedBundle>,
) -> Result<LbRepackResult, String> {
    let (input_lb, replacements, deleted_meshes, byte_patches, text_replacements) = {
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
        if affected_textures.is_empty()
            && guard.deleted_meshes.is_empty()
            && guard.staged_byte_patches.is_empty()
            && guard.staged_text_assets.is_empty()
        {
            return Err("No staged replacements, deleted meshes, material edits, or text edits to repack.".to_string());
        }

        let mut replacements: HashMap<i64, RgbaImage> = HashMap::new();
        for tid in affected_textures {
            let id = tid.parse::<i64>().map_err(|e| e.to_string())?;
            let composited = build_composited_texture(&guard, &tid)?;
            replacements.insert(id, composited);
        }
        let mut deleted_meshes: HashSet<i64> = HashSet::new();
        for mid in &guard.deleted_meshes {
            let id = mid.parse::<i64>().map_err(|e| e.to_string())?;
            deleted_meshes.insert(id);
        }
        (
            input_lb,
            replacements,
            deleted_meshes,
            guard.staged_byte_patches.clone(),
            guard.staged_text_assets.clone(),
        )
    };

    if backup {
        let bak_path = PathBuf::from(format!("{}.bak", input_lb.display()));
        if !bak_path.exists() {
            fs::copy(&input_lb, &bak_path)
                .map_err(|e| format!("Failed to create backup {}: {e}", bak_path.display()))?;
        }
    }

    let (replaced_count, bytes_written) = repack_lb_with_edits(
        &input_lb,
        Path::new(out_path),
        &replacements,
        &deleted_meshes,
        &byte_patches,
        &text_replacements,
    )?;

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

fn extract_single_lb_file(file_str: &str, out_root: &Path, clean_raw: bool) -> usize {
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
                    out_root,
                    &bundle.header.engine_version,
                );
                saved_count += saved.len();
            }
        }
    }
    saved_count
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
    const LARGE_FILE_THRESHOLD: u64 = 32 * 1024 * 1024;
    let out_root = PathBuf::from(&out_dir);
    fs::create_dir_all(&out_root).map_err(|e| e.to_string())?;

    let total = files.len();
    let completed = AtomicUsize::new(0);
    let pngs_total = AtomicUsize::new(0);

    let (large_files, small_files): (Vec<String>, Vec<String>) = files
        .into_iter()
        .partition(|f| fs::metadata(f).map(|m| m.len() > LARGE_FILE_THRESHOLD).unwrap_or(false));

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.max(1))
        .build()
        .map_err(|e| e.to_string())?;

    let report_file = |file_str: &str, saved_count: usize| {
        let p = Path::new(file_str);
        let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
        let total_pngs = pngs_total.fetch_add(saved_count, Ordering::SeqCst) + saved_count;
        on_progress(LbBatchProgress {
            completed: done,
            total,
            current_file: p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| file_str.to_string()),
            pngs_saved: total_pngs,
        });
    };

    let saved_total = pool.install(|| {
        small_files.par_iter().for_each(|file_str| {
            let saved_count = extract_single_lb_file(file_str, &out_root, clean_raw);
            report_file(file_str, saved_count);
        });
        // Process >32 MB files one at a time to avoid multi-GB RAM spikes while still
        // parallelizing block decompression and texture decoding inside each bundle.
        for file_str in &large_files {
            let saved_count = extract_single_lb_file(file_str, &out_root, clean_raw);
            report_file(file_str, saved_count);
        }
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

    #[test]
    fn test_sprite_pixel_rect_rounds_fractional_coords() {
        // Real fractional SpriteAtlas rects observed in ui_texture_alliance_merge.lb
        assert_eq!(
            assets::sprite_pixel_rect((660.0, 698.0, 145.0, 255.99998), 1024, 1024),
            Some((660, 70, 145, 256))
        );
        assert_eq!(
            assets::sprite_pixel_rect((472.0, 0.0, 25.999998, 32.0), 512, 512),
            Some((472, 480, 26, 32))
        );
        assert_eq!(
            assets::sprite_pixel_rect((874.0, 176.0, 29.0, 31.999998), 1024, 1024),
            Some((874, 816, 29, 32))
        );
        // Out-of-bounds rect clamps to None
        assert_eq!(
            assets::sprite_pixel_rect((1024.0, 0.0, 10.0, 10.0), 1024, 1024),
            None
        );
    }

    #[test]
    fn test_repack_preserves_multibundle_and_dup_prefix_and_chunks() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_multi_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        // Bundle 1: large enough (> 256 KB) to require multiple 128 KB blocks
        let mut grad1 = RgbaImage::new(300, 300);
        for (x, y, px) in grad1.enumerate_pixels_mut() {
            *px = Rgba([(x % 256) as u8, (y % 256) as u8, 42, 255]);
        }
        let sf1 = build_minimal_serialized_texture(101, "tex_one", &grad1);
        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x243,
            blocks_info_offset: 0,
        };
        let b1 = build_unityfs_bundle(&hdr, &[("CAB-1".to_string(), 4, sf1)]);

        // Bundle 2: second concatenated UnityFS bundle
        let img2 = make_rgba_image(8, 8, Rgba([10, 20, 30, 255]));
        let sf2 = build_minimal_serialized_texture(202, "tex_two", &img2);
        let b2 = build_unityfs_bundle(&hdr, &[("CAB-2".to_string(), 4, sf2)]);

        // Prepend a duplicate prefix of b1[..128] like real RoK .lb files
        let prefix_len = 128usize;
        let mut lb_bytes = Vec::new();
        lb_bytes.extend_from_slice(&b1[..prefix_len]);
        lb_bytes.extend_from_slice(&b1);
        lb_bytes.extend_from_slice(&b2);

        let in_lb = tmp_dir.join("multi.lb");
        let out_lb = tmp_dir.join("multi_out.lb");
        fs::write(&in_lb, &lb_bytes).unwrap();

        // Replace texture in bundle 1 AND texture in bundle 2
        let mut repl = HashMap::new();
        repl.insert(101, make_rgba_image(300, 300, Rgba([99, 88, 77, 255])));
        repl.insert(202, make_rgba_image(8, 8, Rgba([200, 150, 100, 255])));
        let (count, _) = repack::repack_lb_with_images(&in_lb, &out_lb, &repl).unwrap();
        assert_eq!(count, 2);

        let out_bytes = fs::read(&out_lb).unwrap();
        // Duplicate prefix must match the repacked first bundle's start
        assert_eq!(&out_bytes[..prefix_len], &out_bytes[prefix_len..prefix_len * 2]);

        // ParsedBundle on first bundle should have 0x200 alignment flag set
        let parsed1 = bundle::try_parse_bundle(&out_bytes, prefix_len).unwrap();
        assert_ne!(parsed1.header.flags & 0x200, 0);

        // Both textures from both bundles must still be present and updated
        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(out_lb.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 2);
        let guard = state.lock().unwrap();
        assert_eq!(
            *guard.original_textures.get("101").unwrap().get_pixel(0, 0),
            Rgba([99, 88, 77, 255])
        );
        assert_eq!(
            *guard.original_textures.get("202").unwrap().get_pixel(0, 0),
            Rgba([200, 150, 100, 255])
        );

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_encode_rgba32_preserves_original_texture_metadata() {
        let img = make_rgba_image(4, 4, Rgba([1, 2, 3, 255]));
        // Build a baseline Texture2D object, then customize m_ForcedFallbackFormat, m_Aniso, m_LightmapFormat, m_ColorSpace
        let mut name_buf = Vec::new();
        name_buf.extend_from_slice(&(4i32).to_le_bytes());
        name_buf.extend_from_slice(b"test");
        let mut orig = repack::encode_rgba32_from_image(&name_buf, &img).unwrap();
        let name_end = 8usize;
        // m_ForcedFallbackFormat at name_end..name_end+4 -> 4
        orig[name_end..name_end + 4].copy_from_slice(&4i32.to_le_bytes());
        // m_Aniso is at name_end + 4 + 4 + 24 + 4 + 4 + 4 + 4 + 4 + 4 = name_end + 56
        let aniso_off = name_end + 56;
        orig[aniso_off..aniso_off + 4].copy_from_slice(&16i32.to_le_bytes());
        // m_LightmapFormat at aniso_off + 20, m_ColorSpace at aniso_off + 24
        orig[aniso_off + 20..aniso_off + 24].copy_from_slice(&6i32.to_le_bytes());
        orig[aniso_off + 24..aniso_off + 28].copy_from_slice(&0i32.to_le_bytes());

        let img2 = make_rgba_image(4, 4, Rgba([9, 8, 7, 255]));
        let patched = repack::encode_rgba32_from_image(&orig, &img2).unwrap();
        assert_eq!(
            i32::from_le_bytes(patched[name_end..name_end + 4].try_into().unwrap()),
            4
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off..aniso_off + 4].try_into().unwrap()),
            16
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off + 20..aniso_off + 24].try_into().unwrap()),
            6
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off + 24..aniso_off + 28].try_into().unwrap()),
            0
        );
    }

    #[test]
    fn test_mesh_decode_and_get_mesh_data() {
        // Construct a minimal Unity 2022.3 Mesh object (1 triangle, 3 vertices, Float32 positions)
        let mut mesh_obj = Vec::new();
        let name = b"tri_mesh";
        mesh_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        mesh_obj.extend_from_slice(name);
        while mesh_obj.len() % 4 != 0 {
            mesh_obj.push(0);
        }
        // m_SubMeshes: count = 1
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // firstByte
        mesh_obj.extend_from_slice(&3u32.to_le_bytes()); // indexCount
        mesh_obj.extend_from_slice(&0i32.to_le_bytes()); // topology = Triangles
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // baseVertex
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // firstVertex
        mesh_obj.extend_from_slice(&3u32.to_le_bytes()); // vertexCount
        mesh_obj.extend_from_slice(&[0u8; 24]); // localAABB
        // m_Shapes (4 empty vecs)
        mesh_obj.extend_from_slice(&[0u8; 16]);
        // m_BindPose, m_BoneNameHashes, m_RootBoneNameHash, m_BonesAABB, m_VariableBoneCountWeights
        mesh_obj.extend_from_slice(&[0u8; 20]);
        // m_MeshCompression..m_KeepIndices
        mesh_obj.extend_from_slice(&[0u8; 4]);
        // m_IndexFormat = 0 (UInt16)
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        // m_IndexBuffer: 6 bytes (0, 1, 2) + 2 align
        mesh_obj.extend_from_slice(&6i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u16.to_le_bytes());
        mesh_obj.extend_from_slice(&1u16.to_le_bytes());
        mesh_obj.extend_from_slice(&2u16.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 2]);
        // m_VertexData: vertexCount = 3, 1 channel (stream=0, off=0, fmt=0 Float32, dim=3)
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8, 0u8, 0u8, 3u8]);
        // vdata: 3 vertices * 12 bytes = 36 bytes
        mesh_obj.extend_from_slice(&36i32.to_le_bytes());
        for p in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            mesh_obj.extend_from_slice(&p.to_le_bytes());
        }

        // Wrap in SerializedFile v17
        let unity_ver = b"2022.3.10f1\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&43i32.to_le_bytes()); // CLASS_ID_MESH
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&777i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(mesh_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&mesh_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-mesh".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_mesh_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("mesh_only.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 0);
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(summary.meshes[0].name, "tri_mesh");
        assert_eq!(summary.meshes[0].vertex_count, 3);
        assert_eq!(summary.meshes[0].triangle_count, 1);

        let data = get_mesh_data_impl("777", &state).unwrap();
        assert_eq!(data.vertices.len(), 9);
        assert_eq!(data.normals.len(), 9); // computed normals
        assert_eq!(data.indices, vec![0, 1, 2]);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_ezfastbin_mesh_decode() {
        // Construct a minimal TextAsset (class_id = 49) with an ezfastbin payload
        let mut body = vec![0u8; 88];
        let voff: u64 = 88;
        let vcnt: u32 = 3;
        let vstride: u32 = 16; // 12 bytes pos + 4 bytes extra
        let vsize: u32 = vcnt * vstride;
        let ioff: u64 = voff + vsize as u64;
        let icnt: u32 = 3;
        let isize: u32 = icnt * 2;

        body[0..8].copy_from_slice(&voff.to_le_bytes());
        body[8..16].copy_from_slice(&ioff.to_le_bytes());
        body[56..60].copy_from_slice(&vsize.to_le_bytes());
        body[60..64].copy_from_slice(&vcnt.to_le_bytes());
        body[64..68].copy_from_slice(&vstride.to_le_bytes());
        body[72..76].copy_from_slice(&isize.to_le_bytes());
        body[76..80].copy_from_slice(&icnt.to_le_bytes());
        body[84..88].copy_from_slice(&1u32.to_le_bytes());

        for p in [
            [0.0f32, 0.0, 0.0],
            [2.0f32, 0.0, 0.0],
            [0.0f32, 2.0, 0.0],
        ] {
            for c in p {
                body.extend_from_slice(&c.to_le_bytes());
            }
            body.extend_from_slice(&0u32.to_le_bytes());
        }
        for idx in [0u16, 1, 2] {
            body.extend_from_slice(&idx.to_le_bytes());
        }
        // 40-byte submesh + 20-byte footer
        let sm_off = body.len();
        body.resize(sm_off + 60, 0);
        body[16..24].copy_from_slice(&((sm_off + 40) as u64).to_le_bytes()); // o2_off
        let s18 = (body.len() - 20) as u32;
        body[88..92].copy_from_slice(&1u32.to_le_bytes());
        body[92..96].copy_from_slice(&s18.to_le_bytes());

        let mut script = Vec::new();
        script.extend_from_slice(&14u32.to_le_bytes());
        script.extend_from_slice(b"ezfastbin\0");
        script.extend_from_slice(&0.01f32.to_le_bytes());
        script.extend_from_slice(&s18.to_le_bytes());
        script.extend_from_slice(&body);

        let mut text_obj = Vec::new();
        let name = b"ez_tri";
        text_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        text_obj.extend_from_slice(name);
        while text_obj.len() % 4 != 0 {
            text_obj.push(0);
        }
        text_obj.extend_from_slice(&(script.len() as i32).to_le_bytes());
        text_obj.extend_from_slice(&script);

        let unity_ver = b"2022.3.62f3\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&49i32.to_le_bytes()); // CLASS_ID_TEXT_ASSET
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&888i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(text_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&text_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-ez".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_ez_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("ez_mesh.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(summary.meshes[0].name, "ez_tri");
        assert_eq!(summary.meshes[0].vertex_count, 3);
        assert_eq!(summary.meshes[0].triangle_count, 1);

        let data = get_mesh_data_impl("888", &state).unwrap();
        assert_eq!(data.indices, vec![0, 1, 2]);
        assert_eq!(data.vertices[3], 2.0);

        // Stage deletion of ezfastbin mesh and repack
        let deleted = stage_delete_meshes_impl(&["888".to_string()], &state).unwrap();
        assert_eq!(deleted, vec!["888".to_string()]);
        let repacked_path = tmp_dir.join("ez_mesh_deleted.lb");
        let repack_res = repack_lb_impl(repacked_path.to_str().unwrap(), false, &state).unwrap();
        assert_eq!(repack_res.replaced_count, 1);

        // Re-open repacked bundle and verify zero-area degenerate mesh
        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(repacked_path.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.meshes.len(), 1);
        assert_eq!(summary2.meshes[0].vertex_count, 3);
        assert_eq!(summary2.meshes[0].triangle_count, 1);
        let data2 = get_mesh_data_impl("888", &state2).unwrap();
        assert!(data2.vertices.iter().all(|&v| v == 0.0));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_delete_unity_mesh_repack_roundtrip() {
        let mut mesh_obj = Vec::new();
        let name = b"big_mesh";
        mesh_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        mesh_obj.extend_from_slice(name);
        while mesh_obj.len() % 4 != 0 {
            mesh_obj.push(0);
        }
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 24]);
        mesh_obj.extend_from_slice(&[0u8; 16]);
        mesh_obj.extend_from_slice(&[0u8; 20]);
        mesh_obj.extend_from_slice(&[0u8; 4]);
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        mesh_obj.extend_from_slice(&6i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u16.to_le_bytes());
        mesh_obj.extend_from_slice(&1u16.to_le_bytes());
        mesh_obj.extend_from_slice(&2u16.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 2]);
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8, 0u8, 0u8, 3u8]);
        mesh_obj.extend_from_slice(&36i32.to_le_bytes());
        for p in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0] {
            mesh_obj.extend_from_slice(&p.to_le_bytes());
        }

        let unity_ver = b"2022.3.62f3\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&43i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&999i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(mesh_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&mesh_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-m".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_delm_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("unity_mesh.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let _ = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        stage_delete_meshes_impl(&["999".to_string()], &state).unwrap();
        let out_lb = tmp_dir.join("unity_mesh_out.lb");
        let res = repack_lb_impl(out_lb.to_str().unwrap(), false, &state).unwrap();
        assert_eq!(res.replaced_count, 1);

        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(out_lb.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.meshes[0].name, "big_mesh");
        let data2 = get_mesh_data_impl("999", &state2).unwrap();
        assert!(data2.vertices.iter().all(|&v| v == 0.0));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_crop_sprite_rgba_masks_overlapping_neighbor() {
        let mut atlas = RgbaImage::new(10, 10);
        for py in 0..10 {
            for px in 0..10 {
                if px + py < 10 {
                    atlas.put_pixel(px, py, Rgba([255, 0, 0, 255]));
                } else {
                    atlas.put_pixel(px, py, Rgba([0, 0, 255, 255]));
                }
            }
        }
        let tris = vec![[(0.0_f32, 0.0_f32), (10.0, 0.0), (0.0, 10.0)]];
        let cropped = crop_sprite_rgba(&atlas, 0, 0, 10, 10, Some(&tris)).unwrap();
        assert_eq!(cropped.get_pixel(1, 1).0, [255, 0, 0, 255]);
        assert_eq!(cropped.get_pixel(8, 8).0, [0, 0, 0, 0]);
    }

    #[test]
    fn test_export_png_impl_applies_sprite_mesh_mask() {
        let mut atlas = RgbaImage::new(10, 10);
        for py in 0..10 {
            for px in 0..10 {
                atlas.put_pixel(px, py, Rgba([20, 200, 40, 255]));
            }
        }
        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("1".to_string(), atlas);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "2".to_string(),
            name: "masked_spr".to_string(),
            texture_path_id: "1".to_string(),
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        });
        bundle.sprite_masks.insert(
            "2".to_string(),
            vec![[(0.0_f32, 0.0_f32), (5.0, 0.0), (0.0, 5.0)]],
        );

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_mask_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out_png = tmp_dir.join("masked.png");
        let state = Mutex::new(bundle);
        export_png_impl("sprite", "2", out_png.to_str().unwrap(), &state).unwrap();

        let exported = image::open(&out_png).unwrap().to_rgba8();
        assert_eq!(exported.get_pixel(1, 1).0, [20, 200, 40, 255]);
        assert_eq!(exported.get_pixel(8, 8).0, [0, 0, 0, 0]);
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_detect_alpha_islands_and_virtual_slicing() {
        let mut tex = RgbaImage::new(32, 32);
        // Island 1: (2, 2) .. (7, 7) -> 5x5 = 25 px
        for py in 2..7 {
            for px in 2..7 {
                tex.put_pixel(px, py, Rgba([255, 0, 0, 255]));
            }
        }
        // Island 2: (16, 16) .. (22, 22) -> 6x6 = 36 px
        for py in 16..22 {
            for px in 16..22 {
                tex.put_pixel(px, py, Rgba([0, 255, 0, 255]));
            }
        }
        // Noise speck: 2x2 = 4 px (< min_pixels=16)
        for py in 28..30 {
            for px in 2..4 {
                tex.put_pixel(px, py, Rgba([0, 0, 255, 255]));
            }
        }

        let islands = detect_alpha_islands(&tex, 8, 16, 256);
        assert_eq!(islands, vec![(2, 2, 5, 5), (16, 16, 6, 6)]);

        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("99".to_string(), tex);
        let state = Mutex::new(bundle);

        let virt_islands =
            slice_texture_virtual_sprites_impl("99", "islands", 4, 4, &state).unwrap();
        assert_eq!(virt_islands.len(), 2);
        assert!(virt_islands[0].path_id.starts_with("virt:99:"));

        let virt_grid = slice_texture_virtual_sprites_impl("99", "grid", 2, 2, &state).unwrap();
        assert_eq!(virt_grid.len(), 4);
        assert_eq!((virt_grid[0].x, virt_grid[0].y, virt_grid[0].width, virt_grid[0].height), (0, 0, 16, 16));

        let cleared = slice_texture_virtual_sprites_impl("99", "clear", 1, 1, &state).unwrap();
        assert!(cleared.is_empty());
    }

    #[test]
    fn test_rename_and_batch_export_selected_sprites_sanitizes_colon() {
        let mut tex = RgbaImage::new(16, 16);
        for py in 0..16 {
            for px in 0..16 {
                tex.put_pixel(px, py, Rgba([10, 120, 220, 255]));
            }
        }
        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("77".to_string(), tex);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "virt:77:1".to_string(),
            name: "frame_one".to_string(),
            texture_path_id: "77".to_string(),
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        });
        bundle.sprites.push(LbSpriteMeta {
            path_id: "virt:77:2".to_string(),
            name: "frame_two".to_string(),
            texture_path_id: "77".to_string(),
            x: 8,
            y: 8,
            width: 8,
            height: 8,
        });

        let state = Mutex::new(bundle);
        let renamed = rename_sprite_impl("virt:77:1", "custom_part_A", &state).unwrap();
        assert_eq!(renamed.name, "custom_part_A");

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_bexp_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        let saved = export_selected_sprites_impl(
            &["virt:77:1".to_string(), "virt:77:2".to_string()],
            tmp_dir.to_str().unwrap(),
            &state,
        )
        .unwrap();
        assert_eq!(saved, 2);
        assert!(tmp_dir.join("custom_part_A_virt_77_1.png").exists());
        assert!(tmp_dir.join("frame_two_virt_77_2.png").exists());
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_stage_and_revert_material_prop() {
        let mut bundle = LoadedBundle::default();
        bundle.materials.insert(
            "555".to_string(),
            DecodedMaterial {
                path_id: 555,
                name: "AvatarFrame_250_Ani_Material".to_string(),
                big_endian: false,
                texture_path_id: None,
                props: vec![self::assets::MaterialProp {
                    name: "_Cutoff".to_string(),
                    kind: "float".to_string(),
                    offset: 64,
                    values: vec![0.1],
                }],
            },
        );
        let state = Mutex::new(bundle);
        stage_material_prop_impl("555", 64, vec![0.45], &state).unwrap();
        {
            let guard = state.lock().unwrap();
            let patches = guard.staged_byte_patches.get(&555).unwrap();
            assert_eq!(patches.len(), 1);
            assert_eq!(patches[0].0, 64);
            assert_eq!(patches[0].1, 0.45_f32.to_le_bytes());
        }
        revert_material_impl("555", &state).unwrap();
        assert!(state.lock().unwrap().staged_byte_patches.is_empty());
    }

    #[test]
    fn test_text_asset_stage_export_and_revert() {
        let mut bundle = LoadedBundle::default();
        bundle.text_assets.insert(
            "888".to_string(),
            DecodedTextAsset {
                path_id: 888,
                name: "ui_AvatarFrameAnim_01.atlas".to_string(),
                bytes: b"page.png\nsize: 512,512\n".to_vec(),
                is_text: true,
            },
        );
        let state = Mutex::new(bundle);

        let c1 = get_text_asset_content_impl("888", &state).unwrap();
        assert!(c1.is_text);
        assert_eq!(c1.text.as_deref(), Some("page.png\nsize: 512,512\n"));

        stage_text_asset_impl("888", "page.png\nsize: 1024,1024\n".to_string(), &state).unwrap();
        let c2 = get_text_asset_content_impl("888", &state).unwrap();
        assert_eq!(c2.text.as_deref(), Some("page.png\nsize: 1024,1024\n"));

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_ta_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out_file = tmp_dir.join("out.atlas");
        export_text_asset_impl("888", out_file.to_str().unwrap(), &state).unwrap();
        assert_eq!(
            fs::read_to_string(&out_file).unwrap(),
            "page.png\nsize: 1024,1024\n"
        );

        revert_text_asset_impl("888", &state).unwrap();
        let c3 = get_text_asset_content_impl("888", &state).unwrap();
        assert_eq!(c3.text.as_deref(), Some("page.png\nsize: 512,512\n"));
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_parse_and_edit_spine_36_skel() {
        let mut skel_bytes = Vec::new();
        // hash "abc" (varint len = 4)
        skel_bytes.push(4);
        skel_bytes.extend_from_slice(b"abc");
        // version "3.6.53" (varint len = 7)
        skel_bytes.push(7);
        skel_bytes.extend_from_slice(b"3.6.53");
        // width=100.0, height=200.0
        skel_bytes.extend_from_slice(&100.0_f32.to_be_bytes());
        skel_bytes.extend_from_slice(&200.0_f32.to_be_bytes());
        // nonessential = true, fps = 30.0, images = "" (1)
        skel_bytes.push(1);
        skel_bytes.extend_from_slice(&30.0_f32.to_be_bytes());
        skel_bytes.push(1);
        // 1 bone: "root" (5)
        skel_bytes.push(1);
        skel_bytes.push(5);
        skel_bytes.extend_from_slice(b"root");
        for f in [0.0_f32, 10.0, 20.0, 1.0, 1.0, 0.0, 0.0, 0.0] {
            skel_bytes.extend_from_slice(&f.to_be_bytes());
        }
        skel_bytes.push(0); // transformMode
        skel_bytes.extend_from_slice(&0i32.to_be_bytes()); // color

        let summary = skel::parse_skel_summary(&skel_bytes).unwrap();
        assert_eq!(summary.version, "3.6.53");
        assert_eq!(summary.width, 100.0);
        assert_eq!(summary.fps, Some(30.0));
        assert_eq!(summary.bones.len(), 1);
        assert_eq!(summary.bones[0].name, "root");
        assert_eq!(summary.bones[0].x, 10.0);

        let edited = skel::apply_skel_edits(
            &skel_bytes,
            &[
                (summary.fps_offset.unwrap(), 60.0),
                (summary.bones[0].float_offset + 4, 42.5),
            ],
        )
        .unwrap();
        let summary2 = skel::parse_skel_summary(&edited).unwrap();
        assert_eq!(summary2.fps, Some(60.0));
        assert_eq!(summary2.bones[0].x, 42.5);
    }
}
