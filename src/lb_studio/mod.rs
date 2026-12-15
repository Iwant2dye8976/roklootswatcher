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
mod tests;
