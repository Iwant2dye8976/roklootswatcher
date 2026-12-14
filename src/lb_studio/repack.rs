use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use image::{DynamicImage, RgbaImage};

use super::assets::parse_unity_version;
use super::bundle::{self, find_bundle_starts, try_parse_bundle, UNITYFS_MAGIC};

const CLASS_ID_TEXTURE2D: i32 = 28;
const CLASS_ID_MESH: i32 = 43;
const CLASS_ID_TEXT_ASSET: i32 = 49;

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

pub fn encode_empty_mesh(orig_obj: &[u8], unity_ver: (u32, u32, u32)) -> Result<Vec<u8>, String> {
    let raw_len_bytes: [u8; 4] = orig_obj
        .get(0..4)
        .ok_or_else(|| "Mesh object too short".to_string())?
        .try_into()
        .unwrap();
    let raw_len = i32::from_le_bytes(raw_len_bytes);
    if raw_len < 0 {
        return Err("Invalid Mesh name length".to_string());
    }
    let name_end = (4usize.saturating_add(raw_len as usize).saturating_add(3)) & !3;
    let name_slice = orig_obj
        .get(..name_end)
        .ok_or_else(|| "Invalid Mesh name length".to_string())?;

    let mut out = Vec::with_capacity(name_end + 320);
    out.extend_from_slice(name_slice);
    // m_SubMeshes: 1 degenerate triangle submesh (3 zero-area vertices)
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // firstByte
    out.extend_from_slice(&3u32.to_le_bytes()); // indexCount
    out.extend_from_slice(&0i32.to_le_bytes()); // topology = Triangles
    if unity_ver >= (2017, 3, 0) {
        out.extend_from_slice(&0u32.to_le_bytes()); // baseVertex
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // firstVertex
    out.extend_from_slice(&3u32.to_le_bytes()); // vertexCount
    out.extend_from_slice(&[0u8; 24]); // localAABB
    // m_Shapes (4 empty vecs)
    out.extend_from_slice(&[0u8; 16]);
    // m_BindPose, m_BoneNameHashes, m_RootBoneNameHash
    out.extend_from_slice(&[0u8; 12]);
    if unity_ver >= (2019, 1, 0) {
        // m_BonesAABB, m_VariableBoneCountWeights
        out.extend_from_slice(&[0u8; 8]);
    }
    // m_MeshCompression, m_IsReadable, m_KeepVertices, m_KeepIndices
    out.extend_from_slice(&[0u8, 0, 1, 1]);
    if unity_ver >= (2017, 3, 0) {
        out.extend_from_slice(&0i32.to_le_bytes()); // m_IndexFormat = UInt16
    }
    // m_IndexBuffer: 6 bytes [0, 0, 0] + 2 align
    out.extend_from_slice(&6i32.to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    // m_VertexData: 3 vertices, 1 channel (Position Float32x3), 36 zero bytes
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&[0u8, 0u8, 0u8, 3u8]);
    out.extend_from_slice(&36i32.to_le_bytes());
    out.extend_from_slice(&[0u8; 36]);
    // m_CompressedMesh (10 empty PackedBitVectors: 10 * 20 bytes) + m_UVInfo (4 bytes)
    out.extend_from_slice(&[0u8; 204]);
    // m_LocalAABB (24) + m_MeshUsageFlags (4)
    out.extend_from_slice(&[0u8; 28]);
    if unity_ver >= (2022, 1, 0) {
        out.extend_from_slice(&0i32.to_le_bytes()); // m_CookingOptions
    }
    // m_BakedConvexCollisionMesh (4) + m_BakedTriangleCollisionMesh (4) + m_MeshMetrics[2] (8)
    out.extend_from_slice(&[0u8; 16]);
    if unity_ver >= (2018, 3, 0) {
        // m_StreamData (offset: u64, size: u32, path: empty string i32)
        out.extend_from_slice(&[0u8; 16]);
    }
    Ok(out)
}

pub fn encode_empty_ezfastbin(orig_obj: &[u8]) -> Result<Vec<u8>, String> {
    let raw_len_bytes: [u8; 4] = orig_obj
        .get(0..4)
        .ok_or_else(|| "TextAsset object too short".to_string())?
        .try_into()
        .unwrap();
    let raw_len = i32::from_le_bytes(raw_len_bytes);
    if raw_len < 0 {
        return Err("Invalid TextAsset name length".to_string());
    }
    let name_end = (4usize.saturating_add(raw_len as usize).saturating_add(3)) & !3;
    let name_slice = orig_obj
        .get(..name_end)
        .ok_or_else(|| "Invalid TextAsset name length".to_string())?;
    let script_len_bytes: [u8; 4] = orig_obj
        .get(name_end..name_end + 4)
        .ok_or_else(|| "TextAsset missing script length".to_string())?
        .try_into()
        .unwrap();
    let script_len = i32::from_le_bytes(script_len_bytes) as usize;
    let script = orig_obj
        .get(name_end + 4..name_end + 4 + script_len)
        .ok_or_else(|| "TextAsset script truncated".to_string())?;
    if script.get(4..14) != Some(b"ezfastbin\0") || script.len() < 22 + 88 {
        return Err("Not a valid ezfastbin TextAsset".to_string());
    }
    let orig_body = &script[22..];
    let vstride = u32::from_le_bytes(orig_body[64..68].try_into().unwrap()).max(12);
    let vmask = u32::from_le_bytes(orig_body[68..72].try_into().unwrap());
    let smcnt = u32::from_le_bytes(orig_body[84..88].try_into().unwrap()).max(1);
    let orig_o2 = usize::try_from(u64::from_le_bytes(orig_body[16..24].try_into().unwrap()))
        .unwrap_or(orig_body.len());
    let tail_slice = orig_body.get(orig_o2..).unwrap_or(&[]);

    let voff: usize = 96;
    let vcnt: u32 = 3;
    let vsize: u32 = vcnt * vstride;
    let ioff: usize = (voff + vsize as usize + 7) & !7;
    let icnt: u32 = 3;
    let isize: u32 = icnt * 2;
    let sm_off: usize = (ioff + isize as usize + 7) & !7;
    let o2_off: usize = sm_off + (smcnt as usize) * 40;
    let body_len = o2_off + tail_slice.len();
    // The last 20 bytes of tail_slice are the ezfastbin footer; s18 / body[92..96] store body_len - 20.
    let s18 = body_len.saturating_sub(20) as u32;

    let mut body = vec![0u8; body_len];
    body[0..8].copy_from_slice(&(voff as u64).to_le_bytes());
    body[8..16].copy_from_slice(&(ioff as u64).to_le_bytes());
    body[16..24].copy_from_slice(&(o2_off as u64).to_le_bytes());
    body[24..32].copy_from_slice(&(sm_off as u64).to_le_bytes());
    body[56..60].copy_from_slice(&vsize.to_le_bytes());
    body[60..64].copy_from_slice(&vcnt.to_le_bytes());
    body[64..68].copy_from_slice(&vstride.to_le_bytes());
    body[68..72].copy_from_slice(&vmask.to_le_bytes());
    body[72..76].copy_from_slice(&isize.to_le_bytes());
    body[76..80].copy_from_slice(&icnt.to_le_bytes());
    body[80..84].copy_from_slice(&orig_body[80..84]);
    body[84..88].copy_from_slice(&smcnt.to_le_bytes());
    body[88..92].copy_from_slice(&1u32.to_le_bytes());
    body[92..96].copy_from_slice(&s18.to_le_bytes());
    // Submesh entries at sm_off (40 bytes each): firstVertex=0, vertexCount=3, firstIndex=0, indexCount=3
    for k in 0..(smcnt as usize) {
        let entry = sm_off + k * 40;
        body[entry + 4..entry + 8].copy_from_slice(&3u32.to_le_bytes());
        body[entry + 12..entry + 16].copy_from_slice(&3u32.to_le_bytes());
    }
    if !tail_slice.is_empty() {
        body[o2_off..].copy_from_slice(tail_slice);
    }

    let new_script_len = 22 + body.len();
    let mut out = Vec::with_capacity(name_end + 4 + new_script_len + 4);
    out.extend_from_slice(name_slice);
    out.extend_from_slice(&(new_script_len as i32).to_le_bytes());
    out.extend_from_slice(&script[..18]);
    out.extend_from_slice(&s18.to_le_bytes());
    out.extend_from_slice(&body);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    Ok(out)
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

    // Preserve original Texture2D metadata when orig_obj contains the full 2022.2+ header;
    // fall back to clean defaults when given a minimal name-only stub (e.g. unit test fixtures).
    let mut forced_fallback_format = 0i32;
    let mut downscale_fallback = 0u8;
    let mut alpha_optional = 0u8;
    let mut is_readable = 0u8;
    let mut is_pre_processed = 0u8;
    let mut ignore_mipmap_limit = 0u8;
    let mut mipmap_limit_group_name: &[u8] = &[0, 0, 0, 0];
    let mut streaming_mipmaps_priority = 0i32;
    let mut tex_settings: [u8; 24] = {
        let mut buf = [0u8; 24];
        buf[0..4].copy_from_slice(&1i32.to_le_bytes()); // m_FilterMode = Bilinear
        buf[4..8].copy_from_slice(&1i32.to_le_bytes()); // m_Aniso = 1
        buf[8..12].copy_from_slice(&0.0f32.to_le_bytes()); // m_MipBias = 0.0
        buf[12..16].copy_from_slice(&1i32.to_le_bytes()); // m_WrapU = Clamp
        buf[16..20].copy_from_slice(&1i32.to_le_bytes()); // m_WrapV = Clamp
        buf[20..24].copy_from_slice(&1i32.to_le_bytes()); // m_WrapW = Clamp
        buf
    };
    let mut lightmap_format = 0i32;
    let mut color_space = 1i32; // sRGB

    if orig_obj.len() > name_end {
        let mut p = name_end;
        let parse_orig = (|| -> Result<(), String> {
            forced_fallback_format = read_i32_le(orig_obj, &mut p)?;
            downscale_fallback = read_u8(orig_obj, &mut p)?;
            alpha_optional = read_u8(orig_obj, &mut p)?;
            p = (p + 3) & !3;
            // Skip m_Width, m_Height, m_CompleteImageSize, m_MipsStripped, m_TextureFormat, m_MipCount
            let _ = slice_at(orig_obj, &mut p, 24)?;
            is_readable = read_u8(orig_obj, &mut p)?;
            is_pre_processed = read_u8(orig_obj, &mut p)?;
            ignore_mipmap_limit = read_u8(orig_obj, &mut p)?;
            p = (p + 3) & !3;
            let grp_start = p;
            let grp_len = read_i32_le(orig_obj, &mut p)?;
            if grp_len < 0 {
                return Err("Invalid m_MipmapLimitGroupName length".to_string());
            }
            let grp_padded = (grp_len as usize).saturating_add(3) & !3;
            let _ = slice_at(orig_obj, &mut p, grp_padded)?;
            mipmap_limit_group_name = &orig_obj[grp_start..p];
            // Skip m_StreamingMipmaps (bool + align4)
            let _ = read_u8(orig_obj, &mut p)?;
            p = (p + 3) & !3;
            streaming_mipmaps_priority = read_i32_le(orig_obj, &mut p)?;
            // Skip m_ImageCount, m_TextureDimension (we enforce 1 and 2 for Texture2D)
            let _ = slice_at(orig_obj, &mut p, 8)?;
            tex_settings.copy_from_slice(slice_at(orig_obj, &mut p, 24)?);
            lightmap_format = read_i32_le(orig_obj, &mut p)?;
            color_space = read_i32_le(orig_obj, &mut p)?;
            Ok(())
        })();
        if parse_orig.is_err() {
            // Keep defaults if original object had an unexpected layout
            forced_fallback_format = 0;
            downscale_fallback = 0;
            alpha_optional = 0;
            is_readable = 0;
            is_pre_processed = 0;
            ignore_mipmap_limit = 0;
            mipmap_limit_group_name = &[0, 0, 0, 0];
            streaming_mipmaps_priority = 0;
            lightmap_format = 0;
            color_space = 1;
        }
    }

    let mut out = Vec::with_capacity(128 + rgba.len());
    out.extend_from_slice(name_slice);
    out.extend_from_slice(&forced_fallback_format.to_le_bytes());
    out.push(downscale_fallback);
    out.push(alpha_optional);
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&(rgba.len() as i32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // m_MipsStripped
    out.extend_from_slice(&4i32.to_le_bytes()); // m_TextureFormat = RGBA32
    out.extend_from_slice(&1i32.to_le_bytes()); // m_MipCount = 1
    out.push(is_readable);
    out.push(is_pre_processed);
    out.push(ignore_mipmap_limit);
    out.push(0); // align4
    out.extend_from_slice(mipmap_limit_group_name);
    out.extend_from_slice(&[0, 0, 0, 0]); // m_StreamingMipmaps = false + align4
    out.extend_from_slice(&streaming_mipmaps_priority.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes()); // m_ImageCount = 1
    out.extend_from_slice(&2i32.to_le_bytes()); // m_TextureDimension = Tex2D
    out.extend_from_slice(&tex_settings);
    out.extend_from_slice(&lightmap_format.to_le_bytes());
    out.extend_from_slice(&color_space.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // m_PlatformBlob = empty
    out.extend_from_slice(&(rgba.len() as i32).to_le_bytes());
    out.extend_from_slice(&rgba);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out.extend_from_slice(&0u64.to_le_bytes()); // m_StreamData.offset
    out.extend_from_slice(&0u32.to_le_bytes()); // m_StreamData.size
    out.extend_from_slice(&0i32.to_le_bytes()); // m_StreamData.path
    Ok(out)
}

fn encode_text_asset(orig_slice: &[u8], new_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let name_len = read_i32_le(orig_slice, &mut 0)?;
    if name_len < 0 {
        return Err("Invalid TextAsset name length".to_string());
    }
    let name_end = 4usize
        .checked_add(((name_len as usize) + 3) & !3)
        .ok_or_else(|| "TextAsset name overflow".to_string())?;
    let name_hdr = orig_slice
        .get(0..name_end)
        .ok_or_else(|| "TextAsset header truncated".to_string())?;
    let mut out = Vec::with_capacity(name_end + 4 + ((new_bytes.len() + 3) & !3));
    out.extend_from_slice(name_hdr);
    out.extend_from_slice(&(new_bytes.len() as i32).to_le_bytes());
    out.extend_from_slice(new_bytes);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    Ok(out)
}

pub fn patch_serialized_file_with_images(
    sf_data: &[u8],
    replacements: &HashMap<i64, RgbaImage>,
    fallback_engine_version: &str,
) -> Result<(Vec<u8>, usize), String> {
    patch_serialized_file(
        sf_data,
        replacements,
        &HashSet::new(),
        &HashMap::new(),
        &HashMap::new(),
        fallback_engine_version,
    )
}

pub fn patch_serialized_file(
    sf_data: &[u8],
    replacements: &HashMap<i64, RgbaImage>,
    deleted_meshes: &HashSet<i64>,
    byte_patches: &HashMap<i64, Vec<(usize, Vec<u8>)>>,
    text_replacements: &HashMap<i64, Vec<u8>>,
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

    let unity_ver = parse_unity_version(&unity_ver_str);

    // shortcut: Texture2D repack only emits Unity 2022.2+ layout; add older version layouts if needed
    if !replacements.is_empty() && unity_ver < (2022, 2, 0) {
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
        } else if obj.class_id == CLASS_ID_MESH && deleted_meshes.contains(&obj.path_id) {
            replaced_count += 1;
            encode_empty_mesh(orig_slice, unity_ver)?
        } else if obj.class_id == CLASS_ID_TEXT_ASSET && deleted_meshes.contains(&obj.path_id) {
            replaced_count += 1;
            encode_empty_ezfastbin(orig_slice)?
        } else if obj.class_id == CLASS_ID_TEXT_ASSET {
            if let Some(new_bytes) = text_replacements.get(&obj.path_id) {
                replaced_count += 1;
                encode_text_asset(orig_slice, new_bytes)?
            } else {
                orig_slice.to_vec()
            }
        } else if let Some(patches) = byte_patches.get(&obj.path_id) {
            let mut buf = orig_slice.to_vec();
            let mut applied = false;
            for (off, bytes) in patches {
                if let Some(end) = off.checked_add(bytes.len()) {
                    if end <= buf.len() {
                        buf[*off..end].copy_from_slice(bytes);
                        applied = true;
                    }
                }
            }
            if applied {
                replaced_count += 1;
            }
            buf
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
    const CHUNK_SIZE: usize = 128 * 1024;

    let mut data_blob = Vec::new();
    let mut dir_entries = Vec::new();
    for (idx, (path, flags, bytes)) in nodes.iter().enumerate() {
        if idx > 0 {
            while !data_blob.len().is_multiple_of(16) {
                data_blob.push(0);
            }
        }
        let off = data_blob.len() as i64;
        let sz = bytes.len() as i64;
        data_blob.extend_from_slice(bytes);
        dir_entries.push((off, sz, *flags, path.as_str()));
    }

    // UnityFS expects 128 KB chunked blocks; single multi-MB blocks can crash Unity's reader.
    let mut blocks: Vec<(u32, u32, u16)> = Vec::new();
    let mut comp_data = Vec::new();
    if data_blob.is_empty() {
        blocks.push((0, 0, 0));
    } else {
        for chunk in data_blob.chunks(CHUNK_SIZE) {
            let compressed = lz4_flex::block::compress(chunk);
            if compressed.len() < chunk.len() {
                blocks.push((chunk.len() as u32, compressed.len() as u32, 2));
                comp_data.extend_from_slice(&compressed);
            } else {
                blocks.push((chunk.len() as u32, chunk.len() as u32, 0));
                comp_data.extend_from_slice(chunk);
            }
        }
    }

    let mut bi = Vec::new();
    bi.extend_from_slice(&[0u8; 16]);
    bi.extend_from_slice(&(blocks.len() as u32).to_be_bytes());
    for (usz, csz, fl) in &blocks {
        bi.extend_from_slice(&usz.to_be_bytes());
        bi.extend_from_slice(&csz.to_be_bytes());
        bi.extend_from_slice(&fl.to_be_bytes());
    }
    bi.extend_from_slice(&(dir_entries.len() as u32).to_be_bytes());
    for (off, sz, fl, path) in dir_entries {
        bi.extend_from_slice(&off.to_be_bytes());
        bi.extend_from_slice(&sz.to_be_bytes());
        bi.extend_from_slice(&fl.to_be_bytes());
        bi.extend_from_slice(path.as_bytes());
        bi.push(0);
    }

    let comp_bi_lz4 = lz4_flex::block::compress(&bi);
    let (bi_comp_flag, bi_payload) = if comp_bi_lz4.len() < bi.len() {
        (2u32, comp_bi_lz4)
    } else {
        (0u32, bi.clone())
    };

    let needs_align = header.format >= 7
        || bundle::engine_version_ge(&header.engine_version, (2019, 4, 15));
    let bundle_flags = 0x40u32 | bi_comp_flag | if needs_align { 0x200 } else { 0 };

    let mut out = Vec::new();
    out.extend_from_slice(UNITYFS_MAGIC);
    out.extend_from_slice(&header.format.to_be_bytes());
    out.extend_from_slice(header.player_version.as_bytes());
    out.push(0);
    out.extend_from_slice(header.engine_version.as_bytes());
    out.push(0);
    let size_pos = out.len();
    out.extend_from_slice(&0i64.to_be_bytes());
    out.extend_from_slice(&(bi_payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&(bi.len() as u32).to_be_bytes());
    out.extend_from_slice(&bundle_flags.to_be_bytes());
    if needs_align {
        while !out.len().is_multiple_of(16) {
            out.push(0);
        }
    }
    out.extend_from_slice(&bi_payload);
    if (bundle_flags & 0x200) != 0 {
        while !out.len().is_multiple_of(16) {
            out.push(0);
        }
    }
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
    repack_lb_with_edits(
        input_lb,
        output_lb,
        replacements,
        &HashSet::new(),
        &HashMap::new(),
        &HashMap::new(),
    )
}

pub fn repack_lb_with_edits(
    input_lb: &Path,
    output_lb: &Path,
    replacements: &HashMap<i64, RgbaImage>,
    deleted_meshes: &HashSet<i64>,
    byte_patches: &HashMap<i64, Vec<(usize, Vec<u8>)>>,
    text_replacements: &HashMap<i64, Vec<u8>>,
) -> Result<(usize, usize), String> {
    let buf = fs::read(input_lb)
        .map_err(|e| format!("Failed to read {}: {e}", input_lb.display()))?;
    let starts = find_bundle_starts(&buf);
    let &first_start = starts
        .first()
        .ok_or_else(|| format!("No UnityFS bundle found in {}", input_lb.display()))?;

    // RoK .lb files prepend a `first_start`-byte duplicate of the first bundle's header/start.
    let has_dup_prefix = first_start > 0
        && buf.len() >= first_start.saturating_mul(2)
        && buf[..first_start] == buf[first_start..first_start * 2];

    let mut total_replaced = 0;
    let mut repacked_body = Vec::new();
    let mut cursor = first_start;

    while cursor < buf.len() {
        if buf.get(cursor..cursor + UNITYFS_MAGIC.len()) == Some(UNITYFS_MAGIC) {
            let bundle = try_parse_bundle(&buf, cursor)
                .ok_or_else(|| format!("Failed to parse UnityFS bundle at 0x{cursor:X}"))?;
            let orig_bundle_len = usize::try_from(bundle.header.size)
                .ok()
                .filter(|&sz| sz > 0 && cursor.saturating_add(sz) <= buf.len())
                .ok_or_else(|| format!("Invalid UnityFS bundle size at 0x{cursor:X}"))?;

            let mut new_nodes = Vec::with_capacity(bundle.nodes.len());
            let mut bundle_replaced = 0;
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
                    let (patched, count) = patch_serialized_file(
                        slice,
                        replacements,
                        deleted_meshes,
                        byte_patches,
                        text_replacements,
                        &bundle.header.engine_version,
                    )?;
                    bundle_replaced += count;
                    new_nodes.push((node.path.clone(), node.flags, patched));
                } else {
                    new_nodes.push((node.path.clone(), node.flags, slice.to_vec()));
                }
            }

            if bundle_replaced > 0 {
                total_replaced += bundle_replaced;
                repacked_body.extend_from_slice(&build_unityfs_bundle(&bundle.header, &new_nodes));
            } else {
                // Keep untouched bundles byte-identical in multi-bundle .lb files
                repacked_body.extend_from_slice(&buf[cursor..cursor + orig_bundle_len]);
            }
            cursor += orig_bundle_len;
        } else {
            repacked_body.extend_from_slice(&buf[cursor..]);
            break;
        }
    }

    let mut final_out = Vec::with_capacity(first_start + repacked_body.len());
    if has_dup_prefix && repacked_body.len() >= first_start {
        final_out.extend_from_slice(&repacked_body[..first_start]);
    } else {
        final_out.extend_from_slice(&buf[..first_start]);
    }
    final_out.extend_from_slice(&repacked_body);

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
