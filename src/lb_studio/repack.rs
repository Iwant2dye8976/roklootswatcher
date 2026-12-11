use std::collections::HashMap;
use std::fs;
use std::path::Path;

use image::{DynamicImage, RgbaImage};

use super::assets::parse_unity_version;
use super::bundle::{self, find_bundle_starts, try_parse_bundle, UNITYFS_MAGIC};

const CLASS_ID_TEXTURE2D: i32 = 28;

fn slice_at<'a>(data: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], String> {
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "SerializedFile offset overflow".to_string())?;
    let s = data
        .get(*pos..end)
        .ok_or_else(|| "Unexpected end of SerializedFile".to_string())?;
    *pos = end;
    Ok(s)
}

fn read_u8(data: &[u8], pos: &mut usize) -> Result<u8, String> {
    Ok(slice_at(data, pos, 1)?[0])
}

fn read_u16_le(data: &[u8], pos: &mut usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(slice_at(data, pos, 2)?.try_into().unwrap()))
}

fn read_i32_le(data: &[u8], pos: &mut usize) -> Result<i32, String> {
    Ok(i32::from_le_bytes(slice_at(data, pos, 4)?.try_into().unwrap()))
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(slice_at(data, pos, 4)?.try_into().unwrap()))
}

fn read_i64_le(data: &[u8], pos: &mut usize) -> Result<i64, String> {
    Ok(i64::from_le_bytes(slice_at(data, pos, 8)?.try_into().unwrap()))
}

fn read_u64_le(data: &[u8], pos: &mut usize) -> Result<u64, String> {
    Ok(u64::from_le_bytes(slice_at(data, pos, 8)?.try_into().unwrap()))
}

fn read_u32_be_at(data: &[u8], off: usize) -> Result<u32, String> {
    let s = data
        .get(off..off + 4)
        .ok_or_else(|| "SerializedFile header truncated".to_string())?;
    Ok(u32::from_be_bytes(s.try_into().unwrap()))
}

fn read_u64_be_at(data: &[u8], off: usize) -> Result<u64, String> {
    let s = data
        .get(off..off + 8)
        .ok_or_else(|| "SerializedFile header truncated".to_string())?;
    Ok(u64::from_be_bytes(s.try_into().unwrap()))
}

pub fn encode_rgba32_from_image(orig_obj: &[u8], img: &RgbaImage) -> Result<Vec<u8>, String> {
    let flipped = DynamicImage::ImageRgba8(img.clone()).flipv().to_rgba8();
    let w = flipped.width();
    let h = flipped.height();
    let rgba = flipped.into_raw();

    let raw_len_bytes: [u8; 4] = orig_obj
        .get(0..4)
        .ok_or_else(|| "Texture2D object too short".to_string())?
        .try_into()
        .unwrap();
    let raw_len = i32::from_le_bytes(raw_len_bytes);
    if raw_len < 0 {
        return Err("Invalid Texture2D name length".to_string());
    }
    let name_end = (4usize.saturating_add(raw_len as usize).saturating_add(3)) & !3;
    let name_slice = orig_obj
        .get(..name_end)
        .ok_or_else(|| "Invalid Texture2D name length".to_string())?;

    let mut out = Vec::with_capacity(128 + rgba.len());
    out.extend_from_slice(name_slice);
    out.extend_from_slice(&0i32.to_le_bytes());
    out.push(0);
    out.push(0);
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&(rgba.len() as i32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&4i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.push(0);
    out.push(0);
    out.push(0);
    out.push(0);
    out.extend_from_slice(&0i32.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&[0, 0, 0]);
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&2i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&0.0f32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&(rgba.len() as i32).to_le_bytes());
    out.extend_from_slice(&rgba);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    Ok(out)
}

pub fn patch_serialized_file_with_images(
    sf_data: &[u8],
    replacements: &HashMap<i64, RgbaImage>,
    fallback_engine_version: &str,
) -> Result<(Vec<u8>, usize), String> {
    if sf_data.len() < 48 {
        return Err("SerializedFile too short".to_string());
    }
    let version = read_u32_be_at(sf_data, 8)?;
    let data_offset = if version >= 22 {
        read_u64_be_at(sf_data, 32)? as usize
    } else {
        read_u32_be_at(sf_data, 12)? as usize
    };
    if data_offset > sf_data.len() {
        return Err("SerializedFile data_offset out of bounds".to_string());
    }
    if sf_data[16] != 0 {
        return Err("Big-endian SerializedFile repacking is not supported".to_string());
    }

    let mut pos = if version >= 22 { 48 } else { 20 };
    let unity_ver_str = if version >= 7 {
        let tail = sf_data
            .get(pos..)
            .ok_or_else(|| "Unexpected end of SerializedFile".to_string())?;
        let end = tail
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| "No version cstring".to_string())?;
        let s = String::from_utf8_lossy(&tail[..end]).into_owned();
        pos += end + 1;
        if s.is_empty() {
            fallback_engine_version.to_string()
        } else {
            s
        }
    } else {
        fallback_engine_version.to_string()
    };

    // shortcut: Texture2D repack only emits Unity 2022.2+ layout; add older version layouts if needed
    if parse_unity_version(&unity_ver_str) < (2022, 2, 0) {
        return Err(format!(
            "Repacking Texture2D requires Unity 2022.2+, got {unity_ver_str}"
        ));
    }

    if version >= 8 {
        let _ = slice_at(sf_data, &mut pos, 4)?;
    }
    let enable_type_tree = if version >= 13 {
        read_u8(sf_data, &mut pos)? != 0
    } else {
        true
    };

    let type_count_raw = read_i32_le(sf_data, &mut pos)?;
    if !(0..=100_000).contains(&type_count_raw) {
        return Err("Invalid SerializedFile type count".to_string());
    }
    let type_count = type_count_raw as usize;
    let mut type_class_ids = Vec::with_capacity(type_count);
    for _ in 0..type_count {
        let class_id = read_i32_le(sf_data, &mut pos)?;
        if version >= 16 {
            let _ = read_u8(sf_data, &mut pos)?;
        }
        if version >= 17 {
            let _ = read_u16_le(sf_data, &mut pos)?;
        }
        if version >= 13 {
            if (version < 16 && class_id < 0) || (version >= 16 && class_id == 114) {
                let _ = slice_at(sf_data, &mut pos, 16)?;
            }
            let _ = slice_at(sf_data, &mut pos, 16)?;
        }
        if enable_type_tree {
            if version >= 12 || version == 10 {
                let node_count = read_i32_le(sf_data, &mut pos)?;
                let str_size = read_i32_le(sf_data, &mut pos)?;
                if node_count < 0 || str_size < 0 {
                    return Err("Invalid TypeTree size".to_string());
                }
                let node_bytes = (node_count as usize)
                    .checked_mul(if version >= 19 { 32 } else { 24 })
                    .and_then(|n| n.checked_add(str_size as usize))
                    .ok_or_else(|| "TypeTree size overflow".to_string())?;
                let _ = slice_at(sf_data, &mut pos, node_bytes)?;
            }
            if version >= 21 {
                let dep_count = read_i32_le(sf_data, &mut pos)?;
                if dep_count < 0 {
                    return Err("Invalid TypeTree dependency count".to_string());
                }
                let dep_bytes = (dep_count as usize)
                    .checked_mul(4)
                    .ok_or_else(|| "Dependency count overflow".to_string())?;
                let _ = slice_at(sf_data, &mut pos, dep_bytes)?;
            }
        }
        type_class_ids.push(class_id);
    }
    if (7..14).contains(&version) {
        let _ = slice_at(sf_data, &mut pos, 4)?;
    }

    let obj_count_raw = read_i32_le(sf_data, &mut pos)?;
    if !(0..=1_000_000).contains(&obj_count_raw) {
        return Err("Invalid SerializedFile object count".to_string());
    }
    let obj_count = obj_count_raw as usize;

    struct ObjMeta {
        path_id: i64,
        byte_start: usize,
        byte_size: usize,
        class_id: i32,
        offset_field_pos: usize,
        size_field_pos: usize,
    }

    let mut objs = Vec::with_capacity(obj_count);
    for _ in 0..obj_count {
        let path_id = if version >= 14 {
            pos = (pos + 3) & !3;
            read_i64_le(sf_data, &mut pos)?
        } else {
            read_i32_le(sf_data, &mut pos)? as i64
        };
        let offset_field_pos = pos;
        let byte_start = if version >= 22 {
            read_u64_le(sf_data, &mut pos)? as usize
        } else {
            read_u32_le(sf_data, &mut pos)? as usize
        };
        let size_field_pos = pos;
        let byte_size = read_u32_le(sf_data, &mut pos)? as usize;
        let type_id = read_i32_le(sf_data, &mut pos)?;
        let class_id = if version < 16 {
            let cid = read_u16_le(sf_data, &mut pos)? as i32;
            if version <= 10 {
                let _ = slice_at(sf_data, &mut pos, 2)?;
            }
            if (11..=16).contains(&version) {
                let _ = slice_at(sf_data, &mut pos, 2)?;
            }
            if version == 15 || version == 16 {
                let _ = slice_at(sf_data, &mut pos, 1)?;
            }
            cid
        } else {
            let idx = usize::try_from(type_id)
                .map_err(|_| "Invalid SerializedFile type_id".to_string())?;
            *type_class_ids
                .get(idx)
                .ok_or_else(|| "SerializedFile type_id out of bounds".to_string())?
        };
        objs.push(ObjMeta {
            path_id,
            byte_start,
            byte_size,
            class_id,
            offset_field_pos,
            size_field_pos,
        });
    }

    if data_offset < pos || data_offset > sf_data.len() {
        return Err("SerializedFile data_offset overlaps metadata".to_string());
    }

    let mut new_sf = sf_data[..data_offset].to_vec();
    let mut replaced_count = 0;

    for obj in &objs {
        while !new_sf.len().is_multiple_of(8) {
            new_sf.push(0);
        }
        let rel_start = new_sf.len() - data_offset;
        let abs_start = data_offset
            .checked_add(obj.byte_start)
            .ok_or_else(|| "Object offset overflow".to_string())?;
        let abs_end = abs_start
            .checked_add(obj.byte_size)
            .ok_or_else(|| "Object size overflow".to_string())?;
        let orig_slice = sf_data
            .get(abs_start..abs_end)
            .ok_or_else(|| "SerializedFile object bounds invalid".to_string())?;

        let payload = if obj.class_id == CLASS_ID_TEXTURE2D {
            if let Some(img) = replacements.get(&obj.path_id) {
                replaced_count += 1;
                encode_rgba32_from_image(orig_slice, img)?
            } else {
                orig_slice.to_vec()
            }
        } else {
            orig_slice.to_vec()
        };
        let new_size = payload.len();
        new_sf.extend_from_slice(&payload);
        if version >= 22 {
            new_sf[obj.offset_field_pos..obj.offset_field_pos + 8]
                .copy_from_slice(&(rel_start as u64).to_le_bytes());
        } else {
            new_sf[obj.offset_field_pos..obj.offset_field_pos + 4]
                .copy_from_slice(&(rel_start as u32).to_le_bytes());
        }
        new_sf[obj.size_field_pos..obj.size_field_pos + 4]
            .copy_from_slice(&(new_size as u32).to_le_bytes());
    }

    let total_size = new_sf.len();
    if version >= 22 {
        new_sf[24..32].copy_from_slice(&(total_size as i64).to_be_bytes());
    } else {
        new_sf[4..8].copy_from_slice(&(total_size as u32).to_be_bytes());
    }
    Ok((new_sf, replaced_count))
}

pub fn build_unityfs_bundle(
    header: &bundle::BundleHeader,
    nodes: &[(String, u32, Vec<u8>)],
) -> Vec<u8> {
    let mut data_blob = Vec::new();
    let mut dir_entries = Vec::new();
    for (path, flags, bytes) in nodes {
        let off = data_blob.len() as i64;
        let sz = bytes.len() as i64;
        data_blob.extend_from_slice(bytes);
        dir_entries.push((off, sz, *flags, path.as_str()));
    }
    let comp_data = lz4_flex::block::compress(&data_blob);

    let mut bi = Vec::new();
    bi.extend_from_slice(&[0u8; 16]);
    bi.extend_from_slice(&1u32.to_be_bytes());
    bi.extend_from_slice(&(data_blob.len() as u32).to_be_bytes());
    bi.extend_from_slice(&(comp_data.len() as u32).to_be_bytes());
    bi.extend_from_slice(&2u16.to_be_bytes());
    bi.extend_from_slice(&(dir_entries.len() as u32).to_be_bytes());
    for (off, sz, fl, path) in dir_entries {
        bi.extend_from_slice(&off.to_be_bytes());
        bi.extend_from_slice(&sz.to_be_bytes());
        bi.extend_from_slice(&fl.to_be_bytes());
        bi.extend_from_slice(path.as_bytes());
        bi.push(0);
    }
    let comp_bi = lz4_flex::block::compress(&bi);

    let mut out = Vec::new();
    out.extend_from_slice(UNITYFS_MAGIC);
    out.extend_from_slice(&header.format.to_be_bytes());
    out.extend_from_slice(header.player_version.as_bytes());
    out.push(0);
    out.extend_from_slice(header.engine_version.as_bytes());
    out.push(0);
    let size_pos = out.len();
    out.extend_from_slice(&0i64.to_be_bytes());
    out.extend_from_slice(&(comp_bi.len() as u32).to_be_bytes());
    out.extend_from_slice(&(bi.len() as u32).to_be_bytes());
    out.extend_from_slice(&(0x42u32).to_be_bytes());
    while !out.len().is_multiple_of(16) {
        out.push(0);
    }
    out.extend_from_slice(&comp_bi);
    out.extend_from_slice(&comp_data);
    let total_len = out.len() as i64;
    out[size_pos..size_pos + 8].copy_from_slice(&total_len.to_be_bytes());
    out
}

pub fn repack_lb_with_images(
    input_lb: &Path,
    output_lb: &Path,
    replacements: &HashMap<i64, RgbaImage>,
) -> Result<(usize, usize), String> {
    let buf = fs::read(input_lb)
        .map_err(|e| format!("Failed to read {}: {e}", input_lb.display()))?;
    let starts = find_bundle_starts(&buf);
    let &start = starts
        .first()
        .ok_or_else(|| format!("No UnityFS bundle found in {}", input_lb.display()))?;
    let bundle = try_parse_bundle(&buf, start)
        .ok_or_else(|| format!("Failed to parse UnityFS bundle at 0x{start:X}"))?;

    let mut new_nodes = Vec::with_capacity(bundle.nodes.len());
    let mut total_replaced = 0;
    for node in &bundle.nodes {
        let s = usize::try_from(node.offset)
            .map_err(|_| format!("Negative node offset in {}", node.path))?;
        let sz = usize::try_from(node.size)
            .map_err(|_| format!("Negative node size in {}", node.path))?;
        let e = s
            .checked_add(sz)
            .ok_or_else(|| format!("Node size overflow in {}", node.path))?;
        let slice = bundle
            .decompressed_data
            .get(s..e)
            .ok_or_else(|| format!("Node bounds out of range in {}", node.path))?;
        if !node.path.ends_with(".resS") && !node.path.ends_with(".resource") {
            let (patched, count) = patch_serialized_file_with_images(
                slice,
                replacements,
                &bundle.header.engine_version,
            )?;
            total_replaced += count;
            new_nodes.push((node.path.clone(), node.flags, patched));
        } else {
            new_nodes.push((node.path.clone(), node.flags, slice.to_vec()));
        }
    }

    let repacked_bundle = build_unityfs_bundle(&bundle.header, &new_nodes);
    let mut final_out = Vec::with_capacity(start + repacked_bundle.len());
    final_out.extend_from_slice(&buf[..start]);
    final_out.extend_from_slice(&repacked_bundle);

    let tmp_path = output_lb.with_extension("lb.tmp");
    if fs::write(&tmp_path, &final_out).is_ok() {
        if fs::rename(&tmp_path, output_lb).is_err() {
            let _ = fs::remove_file(&tmp_path);
            fs::write(output_lb, &final_out)
                .map_err(|e| format!("Failed to write {}: {e}", output_lb.display()))?;
        }
    } else {
        fs::write(output_lb, &final_out)
            .map_err(|e| format!("Failed to write {}: {e}", output_lb.display()))?;
    }
    Ok((total_replaced, final_out.len()))
}
