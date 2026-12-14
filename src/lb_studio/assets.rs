use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageBuffer, RgbaImage};
use rayon::prelude::*;

const CLASS_ID_MATERIAL: i32 = 21;
const CLASS_ID_TEXTURE2D: i32 = 28;
const CLASS_ID_MESH: i32 = 43;
const CLASS_ID_TEXT_ASSET: i32 = 49;
const CLASS_ID_SPRITE: i32 = 213;
const CLASS_ID_SPRITE_ATLAS: i32 = 687078895;

struct BinReader<'a> {
    data: &'a [u8],
    pos: usize,
    big_endian: bool,
}

impl<'a> BinReader<'a> {
    fn new(data: &'a [u8], big_endian: bool) -> Self {
        Self {
            data,
            pos: 0,
            big_endian,
        }
    }
    fn align4(&mut self) {
        self.pos = (self.pos + 3) & !3;
    }
    fn read_bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        let slice = self.data.get(self.pos..self.pos.checked_add(len)?)?;
        self.pos += len;
        Some(slice)
    }
    fn read_u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
    fn read_bool(&mut self) -> Option<bool> {
        Some(self.read_u8()? != 0)
    }
    fn read_u16(&mut self) -> Option<u16> {
        let b: [u8; 2] = self.read_bytes(2)?.try_into().ok()?;
        Some(if self.big_endian {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    }
    fn read_i32(&mut self) -> Option<i32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(if self.big_endian {
            i32::from_be_bytes(b)
        } else {
            i32::from_le_bytes(b)
        })
    }
    fn read_u32(&mut self) -> Option<u32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(if self.big_endian {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    }
    fn read_i64(&mut self) -> Option<i64> {
        let b: [u8; 8] = self.read_bytes(8)?.try_into().ok()?;
        Some(if self.big_endian {
            i64::from_be_bytes(b)
        } else {
            i64::from_le_bytes(b)
        })
    }
    fn read_u64(&mut self) -> Option<u64> {
        let b: [u8; 8] = self.read_bytes(8)?.try_into().ok()?;
        Some(if self.big_endian {
            u64::from_be_bytes(b)
        } else {
            u64::from_le_bytes(b)
        })
    }
    fn read_f32(&mut self) -> Option<f32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(if self.big_endian {
            f32::from_be_bytes(b)
        } else {
            f32::from_le_bytes(b)
        })
    }
    fn read_cstring(&mut self) -> Option<String> {
        let slice = self.data.get(self.pos..)?;
        let end = slice.iter().position(|&b| b == 0)?;
        let s = String::from_utf8_lossy(&slice[..end]).into_owned();
        self.pos += end + 1;
        Some(s)
    }
    fn read_aligned_string(&mut self) -> Option<String> {
        let len = self.read_i32()? as usize;
        if len > 10_000_000 {
            return None;
        }
        let bytes = self.read_bytes(len)?;
        self.align4();
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

#[derive(Debug, Clone)]
struct ObjectEntry {
    path_id: i64,
    byte_start: usize,
    byte_size: usize,
    class_id: i32,
}

struct SerializedFile<'a> {
    data: &'a [u8],
    big_endian: bool,
    unity_version: String,
    objects: Vec<ObjectEntry>,
}

fn skip_type_tree(r: &mut BinReader, version: u32) -> Option<()> {
    let node_count = r.read_i32()? as usize;
    let string_buf_size = r.read_i32()? as usize;
    let node_size = if version >= 19 { 32 } else { 24 };
    r.read_bytes(node_count.checked_mul(node_size)?)?;
    r.read_bytes(string_buf_size)?;
    Some(())
}

fn parse_serialized_file<'a>(
    data: &'a [u8],
    fallback_version: &str,
) -> Option<SerializedFile<'a>> {
    let mut r = BinReader::new(data, true);
    let _metadata_size = r.read_u32()?;
    let _file_size = r.read_u32()?;
    let version = r.read_u32()?;
    let mut data_offset = r.read_u32()? as u64;
    let mut big_endian = false;
    if version >= 9 {
        big_endian = r.read_u8()? != 0;
        r.read_bytes(3)?;
    }
    if version >= 22 {
        let _metadata_size64 = r.read_u32()?;
        let _file_size64 = r.read_i64()?;
        data_offset = r.read_u64()?;
        r.read_i64()?;
    }
    r.big_endian = big_endian;
    let unity_version = if version >= 7 {
        let v = r.read_cstring()?;
        if v.is_empty() {
            fallback_version.to_string()
        } else {
            v
        }
    } else {
        fallback_version.to_string()
    };
    if version >= 8 {
        let _ = r.read_i32()?;
    }
    let enable_type_tree = if version >= 13 { r.read_bool()? } else { true };
    let type_count = r.read_i32()? as usize;
    if type_count > 100_000 {
        return None;
    }
    let mut type_class_ids = Vec::with_capacity(type_count);
    for _ in 0..type_count {
        let class_id = r.read_i32()?;
        if version >= 16 {
            let _ = r.read_bool()?;
        }
        if version >= 17 {
            let _ = r.read_u16()?;
        }
        if version >= 13 {
            if (version < 16 && class_id < 0) || (version >= 16 && class_id == 114) {
                r.read_bytes(16)?;
            }
            r.read_bytes(16)?;
        }
        if enable_type_tree {
            if version >= 12 || version == 10 {
                skip_type_tree(&mut r, version)?;
            }
            if version >= 21 {
                let dep_count = r.read_i32()? as usize;
                r.read_bytes(dep_count.checked_mul(4)?)?;
            }
        }
        type_class_ids.push(class_id);
    }
    if (7..14).contains(&version) {
        let _ = r.read_i32()?;
    }
    let object_count = r.read_i32()? as usize;
    if object_count > 1_000_000 {
        return None;
    }
    let mut objects = Vec::with_capacity(object_count);
    for _ in 0..object_count {
        let path_id = if version >= 14 {
            r.align4();
            r.read_i64()?
        } else {
            r.read_i32()? as i64
        };
        let byte_start = if version >= 22 {
            r.read_u64()? as usize
        } else {
            r.read_u32()? as usize
        };
        let byte_size = r.read_u32()? as usize;
        let type_id = r.read_i32()?;
        let class_id = if version < 16 {
            let cid = r.read_u16()? as i32;
            if version <= 10 {
                let _ = r.read_u16()?;
            }
            if (11..=16).contains(&version) {
                let _ = r.read_u16()?;
            }
            if version == 15 || version == 16 {
                let _ = r.read_u8()?;
            }
            cid
        } else {
            *type_class_ids.get(type_id as usize)?
        };
        objects.push(ObjectEntry {
            path_id,
            byte_start: data_offset as usize + byte_start,
            byte_size,
            class_id,
        });
    }
    Some(SerializedFile {
        data,
        big_endian,
        unity_version,
        objects,
    })
}

pub(crate) fn parse_unity_version(ver: &str) -> (u32, u32, u32) {
    let mut parts = ver.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(2019);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(4);
    let patch = parts
        .next()
        .and_then(|s| {
            s.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or(0);
    (major, minor, patch)
}

fn flip_rgba_rows_in_place(buf: &mut [u8], w: u32, h: u32) {
    let row_bytes = (w as usize) * 4;
    let hu = h as usize;
    if row_bytes == 0 || hu <= 1 {
        return;
    }
    for y in 0..(hu / 2) {
        let top = y * row_bytes;
        let bot = (hu - 1 - y) * row_bytes;
        let (head, tail) = buf.split_at_mut(bot);
        head[top..top + row_bytes].swap_with_slice(&mut tail[..row_bytes]);
    }
}

fn crop_rgba_fast(src: &RgbaImage, x: u32, y: u32, cw: u32, ch: u32) -> Option<RgbaImage> {
    let src_w = src.width() as usize;
    let dst_w = cw as usize;
    let dst_h = ch as usize;
    let row_bytes = dst_w * 4;
    let src_raw = src.as_raw();
    let mut dst_raw = vec![0u8; row_bytes * dst_h];
    for row in 0..dst_h {
        let s_off = ((y as usize + row) * src_w + x as usize) * 4;
        let d_off = row * row_bytes;
        dst_raw[d_off..d_off + row_bytes].copy_from_slice(&src_raw[s_off..s_off + row_bytes]);
    }
    ImageBuffer::from_raw(cw, ch, dst_raw)
}

fn decode_texture2d(
    obj_data: &[u8],
    big_endian: bool,
    unity_ver: (u32, u32, u32),
    res_map: &HashMap<String, &[u8]>,
) -> Option<(String, RgbaImage)> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;
    if unity_ver >= (2017, 3, 0) {
        let _ = r.read_i32()?;
        let _ = r.read_bool()?;
        if unity_ver >= (2020, 2, 0) {
            let _ = r.read_bool()?;
        }
        r.align4();
    }
    let width = r.read_i32()? as u32;
    let height = r.read_i32()? as u32;
    let _ = r.read_i32()?;
    if unity_ver >= (2020, 1, 0) {
        let _ = r.read_i32()?;
    }
    let texture_format = r.read_i32()?;
    if unity_ver < (5, 2, 0) {
        let _ = r.read_bool()?;
    } else {
        let _ = r.read_i32()?;
    }
    let _ = r.read_bool()?;
    if unity_ver >= (2020, 1, 0) {
        let _ = r.read_bool()?;
    }
    if unity_ver >= (2019, 3, 0) {
        let _ = r.read_bool()?;
    }
    if unity_ver >= (2022, 2, 0) {
        r.align4();
        let _ = r.read_aligned_string()?;
    }
    if unity_ver >= (2018, 2, 0) {
        let _ = r.read_bool()?;
    }
    r.align4();
    if unity_ver >= (2018, 2, 0) {
        let _ = r.read_i32()?;
    }
    let _ = r.read_i32()?;
    let _ = r.read_i32()?;
    let _ = r.read_i32()?;
    let _ = r.read_i32()?;
    let _ = r.read_f32()?;
    if unity_ver >= (2017, 1, 0) {
        let _ = r.read_i32()?;
        let _ = r.read_i32()?;
        let _ = r.read_i32()?;
    } else {
        let _ = r.read_i32()?;
    }
    let _ = r.read_i32()?;
    if unity_ver >= (3, 5, 0) {
        let _ = r.read_i32()?;
    }
    if unity_ver >= (2020, 2, 0) {
        let blob_len = r.read_i32()? as usize;
        r.read_bytes(blob_len)?;
        r.align4();
    }
    let image_data_len = r.read_i32()? as usize;
    let mut image_data = r.read_bytes(image_data_len)?.to_vec();
    r.align4();
    if image_data.is_empty() && unity_ver >= (5, 3, 0) {
        let stream_offset = if unity_ver >= (2020, 1, 0) {
            r.read_u64()?
        } else {
            r.read_u32()? as u64
        };
        let stream_size = r.read_u32()? as usize;
        let stream_path = r.read_aligned_string()?;
        if !stream_path.is_empty() && stream_size > 0 {
            let file_name = Path::new(&stream_path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(stream_path);
            if let Some(res_bytes) = res_map.get(&file_name) {
                let start = stream_offset as usize;
                if let Some(slice) = res_bytes.get(start..start + stream_size) {
                    image_data = slice.to_vec();
                }
            }
        }
    }
    if image_data.is_empty() || width == 0 || height == 0 {
        return None;
    }
    let mut rgba = decode_pixels(&image_data, width, height, texture_format)?;
    flip_rgba_rows_in_place(&mut rgba, width, height);
    let img: RgbaImage = ImageBuffer::from_raw(width, height, rgba)?;
    Some((name, img))
}

fn decode_pixels(data: &[u8], w: u32, h: u32, fmt: i32) -> Option<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    let mut out = vec![0u8; pixel_count * 4];
    let wu = w as usize;
    let hu = h as usize;
    match fmt {
        1 => {
            for (i, &a) in data.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[255, 255, 255, a]);
            }
        }
        2 => {
            for (i, chunk) in data.as_chunks::<2>().0.iter().take(pixel_count).enumerate() {
                let v = u16::from_le_bytes(*chunk);
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    ((v >> 8) & 0xF) as u8 * 17,
                    ((v >> 4) & 0xF) as u8 * 17,
                    (v & 0xF) as u8 * 17,
                    ((v >> 12) & 0xF) as u8 * 17,
                ]);
            }
        }
        3 => {
            for (i, chunk) in data.as_chunks::<3>().0.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        4 => {
            let len = (pixel_count * 4).min(data.len());
            out[..len].copy_from_slice(&data[..len]);
        }
        5 => {
            for (i, chunk) in data.as_chunks::<4>().0.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[chunk[1], chunk[2], chunk[3], chunk[0]]);
            }
        }
        7 => {
            for (i, chunk) in data.as_chunks::<2>().0.iter().take(pixel_count).enumerate() {
                let v = u16::from_le_bytes(*chunk);
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    (((v >> 11) & 0x1F) * 255 / 31) as u8,
                    (((v >> 5) & 0x3F) * 255 / 63) as u8,
                    ((v & 0x1F) * 255 / 31) as u8,
                    255,
                ]);
            }
        }
        10 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc1(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        12 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc3(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        13 => {
            for (i, chunk) in data.as_chunks::<2>().0.iter().take(pixel_count).enumerate() {
                let v = u16::from_le_bytes(*chunk);
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    ((v >> 12) & 0xF) as u8 * 17,
                    ((v >> 8) & 0xF) as u8 * 17,
                    ((v >> 4) & 0xF) as u8 * 17,
                    (v & 0xF) as u8 * 17,
                ]);
            }
        }
        14 => {
            for (i, chunk) in data.as_chunks::<4>().0.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[chunk[2], chunk[1], chunk[0], chunk[3]]);
            }
        }
        17 => {
            for (i, chunk) in data.as_chunks::<8>().0.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    f16_to_u8(u16::from_le_bytes([chunk[0], chunk[1]])),
                    f16_to_u8(u16::from_le_bytes([chunk[2], chunk[3]])),
                    f16_to_u8(u16::from_le_bytes([chunk[4], chunk[5]])),
                    f16_to_u8(u16::from_le_bytes([chunk[6], chunk[7]])),
                ]);
            }
        }
        25 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc7(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        26 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc4(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        27 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc5(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        34 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc1(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        45 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgb(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        46 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgba1(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        47 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgba8(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        48 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_4_4(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        49 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_5_5(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        50 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_6_6(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        51 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_8_8(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        52 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_10_10(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        53 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc_12_12(data, wu, hu, &mut buf).ok()?;
            bgra_u32_to_rgba(&buf, &mut out);
        }
        63 => {
            for (i, &r) in data.iter().take(pixel_count).enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&[r, r, r, 255]);
            }
        }
        _ => return None,
    }
    Some(out)
}

fn f16_to_u8(bits: u16) -> u8 {
    let sign = (bits >> 15) & 1;
    let exp = ((bits >> 10) & 0x1F) as i32;
    let mant = (bits & 0x3FF) as u32;
    if sign != 0 || (exp == 0 && mant == 0) {
        return 0;
    }
    let val = if exp == 0 {
        (mant as f32) * (2.0_f32).powi(-24)
    } else if exp == 31 {
        if mant == 0 { 1.0 } else { 0.0 }
    } else {
        (1.0 + (mant as f32) / 1024.0) * (2.0_f32).powi(exp - 15)
    };
    (val.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn bgra_u32_to_rgba(src: &[u32], dst: &mut [u8]) {
    for (i, &px) in src.iter().enumerate() {
        dst[i * 4..i * 4 + 4].copy_from_slice(&[
            ((px >> 16) & 0xFF) as u8,
            ((px >> 8) & 0xFF) as u8,
            (px & 0xFF) as u8,
            ((px >> 24) & 0xFF) as u8,
        ]);
    }
}

struct SpriteMeshRaw {
    pos_verts: Option<Vec<(f32, f32)>>,
    uv_verts: Option<Vec<(f32, f32)>>,
    tris: Vec<[usize; 3]>,
    uv_transform: Option<(f32, f32, f32, f32)>,
}

struct SpriteInfo {
    name: String,
    rect: (f32, f32, f32, f32),
    render_data_key: Option<[u8; 24]>,
    texture_path_id: i64,
    mesh: Option<SpriteMeshRaw>,
}

fn parse_sprite_render_mesh(
    r: &mut BinReader,
    big_endian: bool,
    unity_ver: (u32, u32, u32),
) -> Option<SpriteMeshRaw> {
    if unity_ver >= (5, 2, 0) {
        let _alpha_tex = r.read_bytes(12)?;
    }
    if unity_ver >= (2019, 1, 0) {
        let sec_count = r.read_i32()?.max(0) as usize;
        if sec_count > 1024 {
            return None;
        }
        for _ in 0..sec_count {
            let _ = r.read_bytes(12)?;
            let _ = r.read_aligned_string()?;
        }
    }

    // m_SubMeshes
    let sub_count = r.read_i32()?.max(0) as usize;
    if sub_count > 10_000 {
        return None;
    }
    struct SubMeshRange {
        first_byte: u32,
        index_count: u32,
        topology: i32,
    }
    let mut sub_meshes = Vec::with_capacity(sub_count);
    for _ in 0..sub_count {
        let first_byte = r.read_u32()?;
        let index_count = r.read_u32()?;
        let topology = r.read_i32()?;
        if unity_ver >= (2017, 3, 0) {
            let _ = r.read_u32()?; // baseVertex
        }
        let _ = r.read_u32()?; // firstVertex
        let _ = r.read_u32()?; // vertexCount
        let _ = r.read_bytes(24)?; // localAABB
        sub_meshes.push(SubMeshRange {
            first_byte,
            index_count,
            topology,
        });
    }

    // m_IndexBuffer
    let ib_len = r.read_i32()?.max(0) as usize;
    let index_bytes = r.read_bytes(ib_len)?;
    r.align4();

    // m_VertexData
    if unity_ver < (2018, 2, 0) {
        let _current_channels = r.read_u32()?;
    }
    let vertex_count = r.read_u32()? as usize;
    let ch_count = r.read_i32()?.max(0) as usize;
    if ch_count > 64 {
        return None;
    }
    let mut channels = Vec::with_capacity(ch_count);
    for _ in 0..ch_count {
        let stream = r.read_u8()?;
        let offset = r.read_u8()?;
        let format = r.read_u8()?;
        let dimension = r.read_u8()? & 0x0F;
        channels.push((stream, offset, format, dimension));
    }
    let vdata_len = r.read_i32()?.max(0) as usize;
    let vdata = r.read_bytes(vdata_len)?;
    r.align4();

    // m_Bindpose + textureRect + textureRectOffset + atlasRectOffset + settingsRaw + uvTransform
    let mut uv_transform = None;
    if unity_ver >= (2018, 1, 0) {
        if let Some(bp_cnt) = r.read_i32() {
            let bp_cnt = bp_cnt.max(0) as usize;
            if r.read_bytes(bp_cnt.saturating_mul(64)).is_some()
                && r.read_bytes(16).is_some() // textureRect
                && r.read_bytes(8).is_some() // textureRectOffset
                && (unity_ver < (2017, 2, 0) || r.read_bytes(8).is_some()) // atlasRectOffset
                && r.read_u32().is_some() // settingsRaw
            {
                if let (Some(ux), Some(uy), Some(uz), Some(uw)) =
                    (r.read_f32(), r.read_f32(), r.read_f32(), r.read_f32())
                {
                    uv_transform = Some((ux, uy, uz, uw));
                }
            }
        }
    }

    if vertex_count == 0 || vdata.is_empty() || index_bytes.is_empty() || sub_meshes.is_empty() {
        return None;
    }

    let max_stream = channels
        .iter()
        .filter(|c| c.3 > 0)
        .map(|c| c.0 as usize)
        .max()
        .unwrap_or(0);
    let mut stream_stride = vec![0usize; max_stream + 1];
    for &(stream, offset, fmt, dim) in &channels {
        if dim > 0 {
            let end = offset as usize + (dim as usize) * channel_elem_size(fmt);
            let s = stream as usize;
            if end > stream_stride[s] {
                stream_stride[s] = end;
            }
        }
    }
    let mut stream_base = vec![0usize; max_stream + 1];
    let mut cur = 0usize;
    for s in 0..=max_stream {
        stream_base[s] = cur;
        cur += (stream_stride[s] * vertex_count + 15) & !15;
    }

    let read_vec2_channel = |ch: (u8, u8, u8, u8)| -> Option<Vec<(f32, f32)>> {
        if ch.3 < 2 {
            return None;
        }
        let s = ch.0 as usize;
        let stride = *stream_stride.get(s)?;
        let base = *stream_base.get(s)?;
        let es = channel_elem_size(ch.2);
        if es == 0 {
            return None;
        }
        let mut out = Vec::with_capacity(vertex_count);
        for v in 0..vertex_count {
            let off = base + v * stride + ch.1 as usize;
            let x = read_channel_f32(vdata, off, ch.2, big_endian)?;
            let y = read_channel_f32(vdata, off + es, ch.2, big_endian)?;
            out.push((x, y));
        }
        Some(out)
    };

    let pos_verts = channels.first().copied().and_then(read_vec2_channel);
    let uv_verts = channels.get(4).copied().and_then(read_vec2_channel);
    if pos_verts.is_none() && uv_verts.is_none() {
        return None;
    }

    let read_u16_idx = |byte_off: usize| -> Option<usize> {
        let b: [u8; 2] = index_bytes.get(byte_off..byte_off + 2)?.try_into().ok()?;
        Some(if big_endian { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) } as usize)
    };

    let mut tris = Vec::new();
    for sm in &sub_meshes {
        if sm.topology != 0 {
            continue;
        }
        let start = sm.first_byte as usize;
        let count = sm.index_count as usize;
        let mut t = 0usize;
        while t + 2 < count {
            let i0 = read_u16_idx(start + t * 2);
            let i1 = read_u16_idx(start + (t + 1) * 2);
            let i2 = read_u16_idx(start + (t + 2) * 2);
            if let (Some(a), Some(b), Some(c)) = (i0, i1, i2) {
                if a < vertex_count && b < vertex_count && c < vertex_count {
                    tris.push([a, b, c]);
                }
            }
            t += 3;
        }
    }

    if tris.is_empty() {
        return None;
    }

    Some(SpriteMeshRaw {
        pos_verts,
        uv_verts,
        tris,
        uv_transform,
    })
}

fn parse_sprite(
    obj_data: &[u8],
    big_endian: bool,
    unity_ver: (u32, u32, u32),
) -> Option<SpriteInfo> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;
    let rx = r.read_f32()?;
    let ry = r.read_f32()?;
    let rw = r.read_f32()?;
    let rh = r.read_f32()?;
    let _ = r.read_f32()?;
    let _ = r.read_f32()?;
    if unity_ver >= (4, 5, 0) {
        r.read_bytes(16)?;
    }
    let _ = r.read_f32()?;
    if unity_ver >= (5, 4, 2) {
        r.read_bytes(8)?;
    }
    let _ = r.read_u32()?;
    if unity_ver >= (5, 3, 0) {
        let _ = r.read_bool()?;
        r.align4();
    }
    let mut render_data_key = None;
    if unity_ver >= (2017, 1, 0) {
        render_data_key = Some(r.read_bytes(24)?.try_into().ok()?);
        let atlas_tags_len = r.read_i32()? as usize;
        for _ in 0..atlas_tags_len {
            r.read_aligned_string()?;
        }
        let _ = r.read_i32()?;
        let _ = r.read_i64()?;
    }
    let _ = r.read_i32()?;
    let tex_path_id = r.read_i64()?;
    let mesh = parse_sprite_render_mesh(&mut r, big_endian, unity_ver);
    Some(SpriteInfo {
        name,
        rect: (rx, ry, rw, rh),
        render_data_key,
        texture_path_id: tex_path_id,
        mesh,
    })
}

type SpriteAtlasEntry = (i64, (f32, f32, f32, f32), (f32, f32, f32, f32));
type SpriteAtlasMap = HashMap<[u8; 24], SpriteAtlasEntry>;

fn parse_sprite_atlas(
    obj_data: &[u8],
    big_endian: bool,
    unity_ver: (u32, u32, u32),
) -> Option<SpriteAtlasMap> {
    let mut r = BinReader::new(obj_data, big_endian);
    let _ = r.read_aligned_string()?;
    let packed_count = r.read_i32()? as usize;
    r.read_bytes(packed_count.checked_mul(12)?)?;
    let names_count = r.read_i32()? as usize;
    for _ in 0..names_count {
        r.read_aligned_string()?;
    }
    let map_count = r.read_i32()? as usize;
    let mut map = HashMap::with_capacity(map_count);
    for _ in 0..map_count {
        let key: [u8; 24] = r.read_bytes(24)?.try_into().ok()?;
        let _ = r.read_i32()?;
        let tex_path_id = r.read_i64()?;
        let _ = r.read_i32()?;
        let _ = r.read_i64()?;
        let rx = r.read_f32()?;
        let ry = r.read_f32()?;
        let rw = r.read_f32()?;
        let rh = r.read_f32()?;
        r.read_bytes(8)?;
        if unity_ver >= (2017, 2, 0) {
            r.read_bytes(8)?;
        }
        let ux = r.read_f32()?;
        let uy = r.read_f32()?;
        let uz = r.read_f32()?;
        let uw = r.read_f32()?;
        let _ = r.read_f32()?;
        let _ = r.read_u32()?;
        if unity_ver >= (2020, 2, 0) {
            let sec_count = r.read_i32()? as usize;
            for _ in 0..sec_count {
                r.read_bytes(12)?;
                r.read_aligned_string()?;
            }
        }
        map.insert(key, (tex_path_id, (rx, ry, rw, rh), (ux, uy, uz, uw)));
    }
    Some(map)
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "unnamed".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn save_png_fast(img: &RgbaImage, out: &Path) -> bool {
    let Ok(file) = File::create(out) else {
        return false;
    };
    let writer = BufWriter::with_capacity(64 * 1024, file);
    let encoder = PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::NoFilter);
    img.write_with_encoder(encoder).is_ok()
}

pub fn save_png_if_absent(img: &RgbaImage, out: &Path) -> bool {
    let Ok(file) = OpenOptions::new().write(true).create_new(true).open(out) else {
        return false;
    };
    let writer = BufWriter::with_capacity(64 * 1024, file);
    let encoder = PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::NoFilter);
    img.write_with_encoder(encoder).is_ok()
}

pub fn encode_png_fast(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity((img.width() as usize) * (img.height() as usize));
    let encoder = PngEncoder::new_with_quality(&mut buf, CompressionType::Fast, FilterType::NoFilter);
    img.write_with_encoder(encoder).map_err(|e| e.to_string())?;
    Ok(buf)
}

#[derive(Debug, Clone)]
pub struct DecodedMesh {
    pub path_id: i64,
    pub name: String,
    pub vertices: Vec<f32>,
    pub normals: Vec<f32>,
    pub indices: Vec<u32>,
    pub sub_mesh_count: usize,
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = if (bits >> 15) != 0 { -1.0f32 } else { 1.0f32 };
    let exp = ((bits >> 10) & 0x1F) as i32;
    let mant = (bits & 0x3FF) as u32;
    if exp == 0 {
        if mant == 0 {
            0.0
        } else {
            sign * (mant as f32) * 2.0_f32.powi(-24)
        }
    } else if exp == 31 {
        if mant == 0 {
            sign * f32::INFINITY
        } else {
            0.0
        }
    } else {
        sign * (1.0 + (mant as f32) / 1024.0) * 2.0_f32.powi(exp - 15)
    }
}

fn channel_elem_size(fmt: u8) -> usize {
    match fmt {
        0 | 10 | 11 => 4, // Float32, UInt32, SInt32
        1 | 4 | 5 | 8 | 9 => 2, // Float16, UNorm16, SNorm16, UInt16, SInt16
        2 | 3 | 6 | 7 => 1, // UNorm8, SNorm8, UInt8, SInt8
        _ => 4,
    }
}

fn read_channel_f32(buf: &[u8], off: usize, fmt: u8, big_endian: bool) -> Option<f32> {
    let read_u16 = |b: &[u8]| -> u16 {
        if big_endian {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        }
    };
    let read_u32 = |b: &[u8]| -> u32 {
        if big_endian {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        }
    };
    match fmt {
        0 => Some(f32::from_bits(read_u32(buf.get(off..off + 4)?))),
        1 => Some(f16_to_f32(read_u16(buf.get(off..off + 2)?))),
        2 => Some(*buf.get(off)? as f32 / 255.0),
        3 => Some((*buf.get(off)? as i8 as f32 / 127.0).max(-1.0)),
        4 => Some(read_u16(buf.get(off..off + 2)?) as f32 / 65535.0),
        5 => Some((read_u16(buf.get(off..off + 2)?) as i16 as f32 / 32767.0).max(-1.0)),
        _ => None,
    }
}

fn skip_packed_bit_vector(r: &mut BinReader<'_>) -> Option<()> {
    let _num_items = r.read_u32()?;
    let _range = r.read_f32()?;
    let _start = r.read_f32()?;
    let data_len = r.read_i32()? as usize;
    let _ = r.read_bytes(data_len)?;
    r.align4();
    let _bit_size = r.read_u8()?;
    r.align4();
    Some(())
}

fn compute_smooth_normals(vertices: &[f32], indices: &[u32]) -> Vec<f32> {
    let mut normals = vec![0.0f32; vertices.len()];
    for tri in indices.as_chunks::<3>().0 {
        let (ia, ib, ic) = (tri[0] as usize * 3, tri[1] as usize * 3, tri[2] as usize * 3);
        let ux = vertices[ib] - vertices[ia];
        let uy = vertices[ib + 1] - vertices[ia + 1];
        let uz = vertices[ib + 2] - vertices[ia + 2];
        let vx = vertices[ic] - vertices[ia];
        let vy = vertices[ic + 1] - vertices[ia + 1];
        let vz = vertices[ic + 2] - vertices[ia + 2];
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        for idx in [ia, ib, ic] {
            normals[idx] += nx;
            normals[idx + 1] += ny;
            normals[idx + 2] += nz;
        }
    }
    for n in normals.as_chunks_mut::<3>().0 {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-6 {
            n[0] /= len;
            n[1] /= len;
            n[2] /= len;
        } else {
            n[1] = 1.0;
        }
    }
    normals
}

fn decode_ezfastbin_mesh(path_id: i64, obj_data: &[u8], big_endian: bool) -> Option<DecodedMesh> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;
    let script_len = r.read_i32()?;
    if script_len < 22 + 88 {
        return None;
    }
    let script = r.read_bytes(script_len as usize)?;
    if script.get(4..14) != Some(b"ezfastbin\0") {
        return None;
    }
    let body = script.get(22..)?;
    if body.len() < 88 {
        return None;
    }
    let u32_le = |off: usize| -> u32 {
        u32::from_le_bytes(body[off..off + 4].try_into().unwrap())
    };
    let u64_le = |off: usize| -> u64 {
        u64::from_le_bytes(body[off..off + 8].try_into().unwrap())
    };
    let voff = usize::try_from(u64_le(0)).ok()?;
    let ioff = usize::try_from(u64_le(8)).ok()?;
    let vcnt = u32_le(60) as usize;
    let vstride = u32_le(64) as usize;
    let isize = u32_le(72) as usize;
    let icnt = u32_le(76) as usize;
    let sub_mesh_count = (u32_le(84) as usize).max(1);

    if vcnt == 0 || vstride < 12 || icnt < 3 {
        return None;
    }
    let vbytes = body.get(voff..voff.checked_add(vcnt.checked_mul(vstride)?)?)?;
    let ibytes = body.get(ioff..ioff.checked_add(isize)?)?;

    let mut vertices = Vec::with_capacity(vcnt * 3);
    for vi in 0..vcnt {
        let base = vi * vstride;
        vertices.push(f32::from_le_bytes(vbytes[base..base + 4].try_into().unwrap()));
        vertices.push(f32::from_le_bytes(vbytes[base + 4..base + 8].try_into().unwrap()));
        vertices.push(f32::from_le_bytes(vbytes[base + 8..base + 12].try_into().unwrap()));
    }

    let is_u32 = isize >= icnt * 4;
    let mut indices = Vec::with_capacity(icnt);
    for k in (0..icnt.saturating_sub(2)).step_by(3) {
        let (a, b, c) = if is_u32 {
            (
                u32::from_le_bytes(ibytes[k * 4..k * 4 + 4].try_into().unwrap()),
                u32::from_le_bytes(ibytes[(k + 1) * 4..(k + 1) * 4 + 4].try_into().unwrap()),
                u32::from_le_bytes(ibytes[(k + 2) * 4..(k + 2) * 4 + 4].try_into().unwrap()),
            )
        } else {
            (
                u16::from_le_bytes(ibytes[k * 2..k * 2 + 2].try_into().unwrap()) as u32,
                u16::from_le_bytes(ibytes[(k + 1) * 2..(k + 1) * 2 + 2].try_into().unwrap()) as u32,
                u16::from_le_bytes(ibytes[(k + 2) * 2..(k + 2) * 2 + 2].try_into().unwrap()) as u32,
            )
        };
        if (a as usize) < vcnt && (b as usize) < vcnt && (c as usize) < vcnt {
            indices.extend_from_slice(&[a, b, c]);
        }
    }
    if indices.is_empty() {
        return None;
    }

    let normals = compute_smooth_normals(&vertices, &indices);
    Some(DecodedMesh {
        path_id,
        name,
        vertices,
        normals,
        indices,
        sub_mesh_count,
    })
}

fn decode_mesh(
    path_id: i64,
    obj_data: &[u8],
    big_endian: bool,
    unity_ver: (u32, u32, u32),
    res_map: &HashMap<String, &[u8]>,
) -> Option<DecodedMesh> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;

    // m_SubMeshes
    let sub_count = r.read_i32()?.max(0) as usize;
    struct SubMesh {
        first_byte: u32,
        index_count: u32,
        topology: i32,
    }
    let mut sub_meshes = Vec::with_capacity(sub_count);
    for _ in 0..sub_count {
        let first_byte = r.read_u32()?;
        let index_count = r.read_u32()?;
        let topology = r.read_i32()?;
        let _base_vertex = if unity_ver >= (2017, 3, 0) {
            r.read_u32()?
        } else {
            0
        };
        let _first_vertex = r.read_u32()?;
        let _vertex_count = r.read_u32()?;
        let _ = r.read_bytes(24)?; // localAABB (center + extent)
        sub_meshes.push(SubMesh {
            first_byte,
            index_count,
            topology,
        });
    }

    // m_Shapes (BlendShapeData)
    let bs_verts = r.read_i32()?.max(0) as usize;
    let _ = r.read_bytes(bs_verts.checked_mul(40)?)?;
    let bs_shapes = r.read_i32()?.max(0) as usize;
    let _ = r.read_bytes(bs_shapes.checked_mul(12)?)?;
    let bs_channels = r.read_i32()?.max(0) as usize;
    for _ in 0..bs_channels {
        let _ = r.read_aligned_string()?;
        let _ = r.read_bytes(12)?; // nameHash + frameIndex + frameCount
    }
    let bs_weights = r.read_i32()?.max(0) as usize;
    let _ = r.read_bytes(bs_weights.checked_mul(4)?)?;

    // m_BindPose, m_BoneNameHashes, m_RootBoneNameHash, m_BonesAABB, m_VariableBoneCountWeights
    let bind_pose_cnt = r.read_i32()?.max(0) as usize;
    let _ = r.read_bytes(bind_pose_cnt.checked_mul(64)?)?;
    let bone_hash_cnt = r.read_i32()?.max(0) as usize;
    let _ = r.read_bytes(bone_hash_cnt.checked_mul(4)?)?;
    let _root_bone = r.read_u32()?;
    if unity_ver >= (2019, 1, 0) {
        let aabb_cnt = r.read_i32()?.max(0) as usize;
        let _ = r.read_bytes(aabb_cnt.checked_mul(24)?)?;
        let var_cnt = r.read_i32()?.max(0) as usize;
        let _ = r.read_bytes(var_cnt.checked_mul(4)?)?;
    }

    let _mesh_comp = r.read_u8()?;
    let _is_readable = r.read_u8()?;
    let _keep_verts = r.read_u8()?;
    let _keep_indices = r.read_u8()?;
    r.align4();

    let index_format = if unity_ver >= (2017, 3, 0) {
        r.read_i32()?
    } else {
        0
    };
    let ib_len = r.read_i32()?.max(0) as usize;
    let index_bytes = r.read_bytes(ib_len)?;
    r.align4();

    // m_VertexData
    let vertex_count = r.read_u32()? as usize;
    let ch_count = r.read_i32()?.max(0) as usize;
    let mut channels = Vec::with_capacity(ch_count);
    for _ in 0..ch_count {
        let stream = r.read_u8()?;
        let offset = r.read_u8()?;
        let format = r.read_u8()?;
        let dimension = r.read_u8()? & 0x0F;
        channels.push((stream, offset, format, dimension));
    }
    let vdata_len = r.read_i32()?.max(0) as usize;
    let mut vdata = r.read_bytes(vdata_len)?;
    r.align4();

    // Fallback to m_StreamData (.resS) if vertex data is streamed out
    if vdata.is_empty() && vertex_count > 0 && unity_ver >= (2018, 3, 0) {
        for _ in 0..10 {
            skip_packed_bit_vector(&mut r)?;
        }
        let _uv_info = r.read_u32()?;
        let _ = r.read_bytes(24)?; // m_LocalAABB
        let _ = r.read_i32()?; // m_MeshUsageFlags
        if unity_ver >= (2022, 1, 0) {
            let _ = r.read_i32()?; // m_CookingOptions
        }
        let baked_convex = r.read_i32()?.max(0) as usize;
        let _ = r.read_bytes(baked_convex)?;
        r.align4();
        let baked_tri = r.read_i32()?.max(0) as usize;
        let _ = r.read_bytes(baked_tri)?;
        r.align4();
        let _ = r.read_bytes(8)?; // m_MeshMetrics[0..2]
        r.align4();
        let stream_offset = r.read_u64()? as usize;
        let stream_size = r.read_u32()? as usize;
        let stream_path = r.read_aligned_string()?;
        if !stream_path.is_empty() && stream_size > 0 {
            let fname = Path::new(&stream_path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(stream_path);
            if let Some(res_bytes) = res_map.get(&fname) {
                if let Some(slice) = res_bytes.get(stream_offset..stream_offset + stream_size) {
                    vdata = slice;
                }
            }
        }
    }

    if vertex_count == 0 || vdata.is_empty() || index_bytes.is_empty() {
        return None;
    }

    // Compute per-stream stride and base byte offset inside vdata
    let max_stream = channels
        .iter()
        .filter(|c| c.3 > 0)
        .map(|c| c.0 as usize)
        .max()
        .unwrap_or(0);
    let mut stream_stride = vec![0usize; max_stream + 1];
    for &(stream, offset, fmt, dim) in &channels {
        if dim > 0 {
            let end = offset as usize + (dim as usize) * channel_elem_size(fmt);
            let s = stream as usize;
            if end > stream_stride[s] {
                stream_stride[s] = end;
            }
        }
    }
    let mut stream_base = vec![0usize; max_stream + 1];
    let mut cur = 0usize;
    for s in 0..=max_stream {
        stream_base[s] = cur;
        cur += (stream_stride[s] * vertex_count + 15) & !15;
    }

    let pos_ch = channels.first().copied().filter(|c| c.3 >= 3)?;
    let norm_ch = channels.get(1).copied().filter(|c| c.3 >= 3);

    let mut vertices = Vec::with_capacity(vertex_count * 3);
    let mut normals = Vec::with_capacity(vertex_count * 3);
    for vi in 0..vertex_count {
        let p_off = stream_base[pos_ch.0 as usize] + vi * stream_stride[pos_ch.0 as usize] + pos_ch.1 as usize;
        let es = channel_elem_size(pos_ch.2);
        let x = read_channel_f32(vdata, p_off, pos_ch.2, big_endian)?;
        let y = read_channel_f32(vdata, p_off + es, pos_ch.2, big_endian)?;
        let z = read_channel_f32(vdata, p_off + es * 2, pos_ch.2, big_endian)?;
        vertices.extend_from_slice(&[x, y, z]);

        if let Some(nc) = norm_ch {
            let n_off = stream_base[nc.0 as usize] + vi * stream_stride[nc.0 as usize] + nc.1 as usize;
            let nes = channel_elem_size(nc.2);
            let nx = read_channel_f32(vdata, n_off, nc.2, big_endian).unwrap_or(0.0);
            let ny = read_channel_f32(vdata, n_off + nes, nc.2, big_endian).unwrap_or(1.0);
            let nz = read_channel_f32(vdata, n_off + nes * 2, nc.2, big_endian).unwrap_or(0.0);
            normals.extend_from_slice(&[nx, ny, nz]);
        }
    }

    let idx_stride = if index_format == 1 { 4usize } else { 2usize };
    let read_idx = |byte_off: usize| -> Option<u32> {
        if index_format == 1 {
            let b = index_bytes.get(byte_off..byte_off + 4)?;
            Some(if big_endian {
                u32::from_be_bytes([b[0], b[1], b[2], b[3]])
            } else {
                u32::from_le_bytes([b[0], b[1], b[2], b[3]])
            })
        } else {
            let b = index_bytes.get(byte_off..byte_off + 2)?;
            Some(if big_endian {
                u16::from_be_bytes([b[0], b[1]]) as u32
            } else {
                u16::from_le_bytes([b[0], b[1]]) as u32
            })
        }
    };

    let mut indices = Vec::new();
    if sub_meshes.is_empty() {
        let total = index_bytes.len() / idx_stride;
        for k in (0..total.saturating_sub(2)).step_by(3) {
            if let (Some(a), Some(b), Some(c)) = (
                read_idx(k * idx_stride),
                read_idx((k + 1) * idx_stride),
                read_idx((k + 2) * idx_stride),
            ) {
                if (a as usize) < vertex_count
                    && (b as usize) < vertex_count
                    && (c as usize) < vertex_count
                {
                    indices.extend_from_slice(&[a, b, c]);
                }
            }
        }
    } else {
        for sm in &sub_meshes {
            let start = sm.first_byte as usize;
            if sm.topology == 0 {
                // Triangles
                for k in (0..(sm.index_count as usize).saturating_sub(2)).step_by(3) {
                    if let (Some(a), Some(b), Some(c)) = (
                        read_idx(start + k * idx_stride),
                        read_idx(start + (k + 1) * idx_stride),
                        read_idx(start + (k + 2) * idx_stride),
                    ) {
                        if (a as usize) < vertex_count
                            && (b as usize) < vertex_count
                            && (c as usize) < vertex_count
                        {
                            indices.extend_from_slice(&[a, b, c]);
                        }
                    }
                }
            } else if sm.topology == 2 {
                // Quads -> 2 triangles
                for k in (0..(sm.index_count as usize).saturating_sub(3)).step_by(4) {
                    if let (Some(a), Some(b), Some(c), Some(d)) = (
                        read_idx(start + k * idx_stride),
                        read_idx(start + (k + 1) * idx_stride),
                        read_idx(start + (k + 2) * idx_stride),
                        read_idx(start + (k + 3) * idx_stride),
                    ) {
                        if (a as usize) < vertex_count
                            && (b as usize) < vertex_count
                            && (c as usize) < vertex_count
                            && (d as usize) < vertex_count
                        {
                            indices.extend_from_slice(&[a, b, c, a, c, d]);
                        }
                    }
                }
            }
        }
    }

    if indices.is_empty() {
        return None;
    }

    // Compute smooth vertex normals if mesh had no normal channel
    if normals.len() != vertices.len() {
        normals = compute_smooth_normals(&vertices, &indices);
    }

    Some(DecodedMesh {
        path_id,
        name,
        vertices,
        normals,
        indices,
        sub_mesh_count: sub_meshes.len().max(1),
    })
}

pub struct DecodedTexture {
    pub path_id: i64,
    pub name: String,
    pub image: RgbaImage,
}

pub struct DecodedSprite {
    pub path_id: i64,
    pub name: String,
    pub texture_path_id: i64,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub mesh_triangles: Option<Vec<[(f32, f32); 3]>>,
}

fn build_sprite_local_triangles(
    mesh: Option<&SpriteMeshRaw>,
    atlas_uvt: Option<(f32, f32, f32, f32)>,
    x: u32,
    y: u32,
    tw: u32,
    th: u32,
) -> Option<Vec<[(f32, f32); 3]>> {
    let m = mesh?;
    let uvt = atlas_uvt.or(m.uv_transform);
    let local_verts: Vec<(f32, f32)> = if let (Some(pos), Some((ux, uy, uz, uw))) =
        (&m.pos_verts, uvt)
    {
        if ux.abs() > 1e-6 && uz.abs() > 1e-6 {
            pos.iter()
                .map(|&(px, py)| {
                    let ax = px * ux + uy;
                    let ay_unity = py * uz + uw;
                    (ax - x as f32, (th as f32 - ay_unity) - y as f32)
                })
                .collect()
        } else {
            let uv = m.uv_verts.as_ref()?;
            uv.iter()
                .map(|&(u, v)| {
                    (
                        u * tw as f32 - x as f32,
                        (th as f32 - v * th as f32) - y as f32,
                    )
                })
                .collect()
        }
    } else {
        let uv = m.uv_verts.as_ref()?;
        uv.iter()
            .map(|&(u, v)| {
                (
                    u * tw as f32 - x as f32,
                    (th as f32 - v * th as f32) - y as f32,
                )
            })
            .collect()
    };

    let out: Vec<[(f32, f32); 3]> = m
        .tris
        .iter()
        .filter_map(|&[a, b, c]| {
            let va = *local_verts.get(a)?;
            let vb = *local_verts.get(b)?;
            let vc = *local_verts.get(c)?;
            Some([va, vb, vc])
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// Crops a sprite rectangle from an atlas and, when tight polygon mesh triangles are provided,
/// masks out pixels outside the sprite's mesh so overlapping neighboring sprites are excluded.
pub fn crop_sprite_rgba(
    atlas: &RgbaImage,
    x: u32,
    y: u32,
    cw: u32,
    ch: u32,
    mesh_triangles: Option<&[[(f32, f32); 3]]>,
) -> Option<RgbaImage> {
    let mut out = crop_rgba_fast(atlas, x, y, cw, ch)?;
    let Some(tris) = mesh_triangles.filter(|t| !t.is_empty()) else {
        return Some(out);
    };

    let w = cw as usize;
    let h = ch as usize;
    let mut mask = vec![false; w * h];
    let mut any_hit = false;

    for &[(x0, y0), (x1, y1), (x2, y2)] in tris {
        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() < 1e-6 {
            continue;
        }
        let min_x = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let max_x = (x0.max(x1).max(x2).ceil() as usize).min(w.saturating_sub(1));
        let min_y = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let max_y = (y0.max(y1).max(y2).ceil() as usize).min(h.saturating_sub(1));
        if min_x > max_x || min_y > max_y {
            continue;
        }
        let sign = if area > 0.0 { 1.0_f32 } else { -1.0_f32 };
        let eps = -1e-3 * area.abs();
        for py in min_y..=max_y {
            let cy = py as f32 + 0.5;
            let row = py * w;
            for px in min_x..=max_x {
                if mask[row + px] {
                    continue;
                }
                let cx = px as f32 + 0.5;
                let e0 = ((x1 - x0) * (cy - y0) - (y1 - y0) * (cx - x0)) * sign;
                let e1 = ((x2 - x1) * (cy - y1) - (y2 - y1) * (cx - x1)) * sign;
                let e2 = ((x0 - x2) * (cy - y2) - (y0 - y2) * (cx - x2)) * sign;
                if e0 >= eps && e1 >= eps && e2 >= eps {
                    mask[row + px] = true;
                    any_hit = true;
                }
            }
        }
    }

    if any_hit {
        let raw = out.as_mut();
        for (i, &keep) in mask.iter().enumerate() {
            if !keep {
                let off = i * 4;
                raw[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    Some(out)
}

/// Detects connected opaque islands (`alpha > alpha_threshold`) in an RGBA image,
/// returning bounding rects `(x, y, width, height)` sorted top-to-bottom, left-to-right.
pub fn detect_alpha_islands(
    img: &RgbaImage,
    alpha_threshold: u8,
    min_pixels: usize,
    max_islands: usize,
) -> Vec<(u32, u32, u32, u32)> {
    let w = img.width() as usize;
    let h = img.height() as usize;
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let raw = img.as_raw();
    let mut visited = vec![false; w * h];
    let mut queue: Vec<(usize, usize)> = Vec::new();
    let mut boxes: Vec<(u32, u32, u32, u32)> = Vec::new();

    for sy in 0..h {
        for sx in 0..w {
            let start_idx = sy * w + sx;
            if visited[start_idx] || raw[start_idx * 4 + 3] <= alpha_threshold {
                continue;
            }
            visited[start_idx] = true;
            queue.clear();
            queue.push((sx, sy));
            let mut head = 0usize;
            let (mut x0, mut x1) = (sx, sx);
            let (mut y0, mut y1) = (sy, sy);
            let mut count = 0usize;

            while head < queue.len() {
                let (cx, cy) = queue[head];
                head += 1;
                count += 1;
                if cx < x0 {
                    x0 = cx;
                }
                if cx > x1 {
                    x1 = cx;
                }
                if cy < y0 {
                    y0 = cy;
                }
                if cy > y1 {
                    y1 = cy;
                }

                let min_ny = cy.saturating_sub(1);
                let max_ny = (cy + 1).min(h - 1);
                let min_nx = cx.saturating_sub(1);
                let max_nx = (cx + 1).min(w - 1);
                for ny in min_ny..=max_ny {
                    let row = ny * w;
                    for nx in min_nx..=max_nx {
                        let nidx = row + nx;
                        if !visited[nidx] && raw[nidx * 4 + 3] > alpha_threshold {
                            visited[nidx] = true;
                            queue.push((nx, ny));
                        }
                    }
                }
            }

            if count >= min_pixels {
                boxes.push((x0 as u32, y0 as u32, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32));
                if boxes.len() > max_islands {
                    return Vec::new();
                }
            }
        }
    }

    boxes.sort_by_key(|&(x, y, _, _)| (y, x));
    boxes
}

/// Divides `(width, height)` into a uniform `cols × rows` grid of `(x, y, width, height)` rects.
pub fn generate_grid_rects(
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
) -> Vec<(u32, u32, u32, u32)> {
    if width == 0 || height == 0 || cols == 0 || rows == 0 {
        return Vec::new();
    }
    let cols = cols.min(width);
    let rows = rows.min(height);
    let mut rects = Vec::with_capacity((cols * rows) as usize);
    for r in 0..rows {
        let y0 = (r * height) / rows;
        let y1 = ((r + 1) * height) / rows;
        let ch = y1.saturating_sub(y0);
        if ch == 0 {
            continue;
        }
        for c in 0..cols {
            let x0 = (c * width) / cols;
            let x1 = ((c + 1) * width) / cols;
            let cw = x1.saturating_sub(x0);
            if cw > 0 {
                rects.push((x0, y0, cw, ch));
            }
        }
    }
    rects
}

#[derive(Debug, Clone)]
pub struct MaterialProp {
    pub name: String,
    pub kind: String,
    pub offset: usize,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct DecodedMaterial {
    pub path_id: i64,
    pub name: String,
    pub big_endian: bool,
    pub texture_path_id: Option<String>,
    pub props: Vec<MaterialProp>,
}

fn decode_material(
    path_id: i64,
    obj_data: &[u8],
    big_endian: bool,
    unity_ver: (u32, u32, u32),
) -> Option<DecodedMaterial> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;
    let _shader = r.read_bytes(12)?; // PPtr<Shader>

    if unity_ver >= (2021, 2, 0) {
        let valid_cnt = r.read_i32()?.max(0) as usize;
        if valid_cnt > 4096 {
            return None;
        }
        for _ in 0..valid_cnt {
            r.read_aligned_string()?;
        }
        let invalid_cnt = r.read_i32()?.max(0) as usize;
        if invalid_cnt > 4096 {
            return None;
        }
        for _ in 0..invalid_cnt {
            r.read_aligned_string()?;
        }
    } else if unity_ver >= (4, 1, 0) {
        let _ = r.read_aligned_string()?; // m_ShaderKeywords
    }

    if unity_ver >= (5, 0, 0) {
        let _lightmap_flags = r.read_u32()?;
    }
    if unity_ver >= (5, 6, 0) {
        let _instancing = r.read_bool()?;
    }
    if unity_ver >= (5, 6, 2) {
        let _double_sided_gi = r.read_bool()?;
    }
    r.align4();
    if unity_ver >= (4, 3, 0) {
        let _render_queue = r.read_i32()?;
    }
    if unity_ver >= (5, 1, 0) {
        let tag_cnt = r.read_i32()?.max(0) as usize;
        if tag_cnt > 4096 {
            return None;
        }
        for _ in 0..tag_cnt {
            r.read_aligned_string()?;
            r.read_aligned_string()?;
        }
    }
    if unity_ver >= (5, 6, 0) {
        let pass_cnt = r.read_i32()?.max(0) as usize;
        if pass_cnt > 4096 {
            return None;
        }
        for _ in 0..pass_cnt {
            r.read_aligned_string()?;
        }
    }

    let mut props = Vec::new();
    let mut main_tex_id: Option<String> = None;
    let mut fallback_tex_id: Option<String> = None;
    // m_SavedProperties.m_TexEnvs
    let tex_cnt = r.read_i32()?.max(0) as usize;
    if tex_cnt > 4096 {
        return None;
    }
    for _ in 0..tex_cnt {
        let prop_name = r.read_aligned_string()?;
        let file_id = r.read_i32()?;
        let tex_pid = r.read_i64()?;
        if file_id == 0 && tex_pid != 0 {
            if prop_name == "_MainTex" {
                main_tex_id = Some(tex_pid.to_string());
            } else if fallback_tex_id.is_none() {
                fallback_tex_id = Some(tex_pid.to_string());
            }
        }
        let scale_off = r.pos;
        let sx = r.read_f32()?;
        let sy = r.read_f32()?;
        let offset_off = r.pos;
        let ox = r.read_f32()?;
        let oy = r.read_f32()?;
        props.push(MaterialProp {
            name: format!("{prop_name} (Scale)"),
            kind: "tex_scale".to_string(),
            offset: scale_off,
            values: vec![sx, sy],
        });
        props.push(MaterialProp {
            name: format!("{prop_name} (Offset)"),
            kind: "tex_offset".to_string(),
            offset: offset_off,
            values: vec![ox, oy],
        });
    }

    // m_SavedProperties.m_Ints (Unity >= 2021.1)
    if unity_ver >= (2021, 1, 0) {
        let int_cnt = r.read_i32()?.max(0) as usize;
        if int_cnt > 4096 {
            return None;
        }
        for _ in 0..int_cnt {
            let _ = r.read_aligned_string()?;
            let _ = r.read_i32()?;
        }
    }

    // m_SavedProperties.m_Floats
    let float_cnt = r.read_i32()?.max(0) as usize;
    if float_cnt > 4096 {
        return None;
    }
    for _ in 0..float_cnt {
        let prop_name = r.read_aligned_string()?;
        let off = r.pos;
        let val = r.read_f32()?;
        props.push(MaterialProp {
            name: prop_name,
            kind: "float".to_string(),
            offset: off,
            values: vec![val],
        });
    }

    // m_SavedProperties.m_Colors
    let color_cnt = r.read_i32()?.max(0) as usize;
    if color_cnt > 4096 {
        return None;
    }
    for _ in 0..color_cnt {
        let prop_name = r.read_aligned_string()?;
        let off = r.pos;
        let cr = r.read_f32()?;
        let cg = r.read_f32()?;
        let cb = r.read_f32()?;
        let ca = r.read_f32()?;
        props.push(MaterialProp {
            name: prop_name,
            kind: "color".to_string(),
            offset: off,
            values: vec![cr, cg, cb, ca],
        });
    }

    Some(DecodedMaterial {
        path_id,
        name,
        big_endian,
        texture_path_id: main_tex_id.or(fallback_tex_id),
        props,
    })
}

pub fn inspect_materials_bytes(data: &[u8], fallback_version: &str) -> Vec<DecodedMaterial> {
    let Some(sf) = parse_serialized_file(data, fallback_version) else {
        return Vec::new();
    };
    let unity_ver = parse_unity_version(&sf.unity_version);
    sf.objects
        .iter()
        .filter(|o| o.class_id == CLASS_ID_MATERIAL)
        .filter_map(|obj| {
            let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
            decode_material(obj.path_id, slice, sf.big_endian, unity_ver)
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct DecodedTextAsset {
    pub path_id: i64,
    pub name: String,
    pub bytes: Vec<u8>,
    pub is_text: bool,
}

fn decode_text_asset(
    path_id: i64,
    obj_data: &[u8],
    big_endian: bool,
) -> Option<DecodedTextAsset> {
    let mut r = BinReader::new(obj_data, big_endian);
    let name = r.read_aligned_string()?;
    let len = r.read_i32()?;
    if !(0..=64_000_000).contains(&len) {
        return None;
    }
    let bytes = r.read_bytes(len as usize)?;
    // Skip EZFB binary meshes (handled by 3D Models tab)
    if bytes.starts_with(b"EZFB") {
        return None;
    }
    let is_text = !name.to_ascii_lowercase().ends_with(".skel")
        && std::str::from_utf8(bytes).is_ok();
    Some(DecodedTextAsset {
        path_id,
        name,
        bytes: bytes.to_vec(),
        is_text,
    })
}

pub fn inspect_text_assets_bytes(data: &[u8], fallback_version: &str) -> Vec<DecodedTextAsset> {
    let Some(sf) = parse_serialized_file(data, fallback_version) else {
        return Vec::new();
    };
    sf.objects
        .iter()
        .filter(|o| o.class_id == CLASS_ID_TEXT_ASSET)
        .filter_map(|obj| {
            let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
            decode_text_asset(obj.path_id, slice, sf.big_endian)
        })
        .collect()
}

/// Converts Unity bottom-up sprite rect `(x, y, w, h)` to top-down pixel `(x, y, width, height)`,
/// rounding fractional floats (e.g. `255.99998`) to avoid 1px truncation/shift.
pub(crate) fn sprite_pixel_rect(
    rect: (f32, f32, f32, f32),
    tw: u32,
    th: u32,
) -> Option<(u32, u32, u32, u32)> {
    let (rx, ry, rw, rh) = rect;
    let x = rx.max(0.0).round() as u32;
    let w = rw.max(1.0).round() as u32;
    let h = rh.max(1.0).round() as u32;
    let y = th.saturating_sub((ry + rh).max(0.0).round() as u32);
    let cw = w.min(tw.saturating_sub(x));
    let ch = h.min(th.saturating_sub(y));
    (cw > 0 && ch > 0).then_some((x, y, cw, ch))
}

pub type InspectedAssets = (Vec<DecodedTexture>, Vec<DecodedSprite>, Vec<DecodedMesh>);

pub fn inspect_serialized_bytes(
    data: &[u8],
    serialized_name: &str,
    res_map: &HashMap<String, &[u8]>,
    fallback_version: &str,
) -> Result<InspectedAssets, String> {
    let sf = parse_serialized_file(data, fallback_version)
        .ok_or_else(|| format!("Failed to parse SerializedFile {serialized_name}"))?;
    let unity_ver = parse_unity_version(&sf.unity_version);

    let tex_objs: Vec<&ObjectEntry> = sf
        .objects
        .iter()
        .filter(|o| o.class_id == CLASS_ID_TEXTURE2D)
        .collect();
    let textures: Vec<DecodedTexture> = tex_objs
        .par_iter()
        .filter_map(|obj| {
            let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
            let (name, image) = decode_texture2d(slice, sf.big_endian, unity_ver, res_map)?;
            Some(DecodedTexture {
                path_id: obj.path_id,
                name,
                image,
            })
        })
        .collect();

    let tex_dims: HashMap<i64, (u32, u32)> = textures
        .iter()
        .map(|t| (t.path_id, (t.image.width(), t.image.height())))
        .collect();
    let mut atlas_map: SpriteAtlasMap = HashMap::new();
    for obj in &sf.objects {
        if obj.class_id == CLASS_ID_SPRITE_ATLAS {
            if let Some(slice) = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size) {
                if let Some(m) = parse_sprite_atlas(slice, sf.big_endian, unity_ver) {
                    atlas_map.extend(m);
                }
            }
        }
    }

    let mut sprites = Vec::new();
    for obj in &sf.objects {
        if obj.class_id != CLASS_ID_SPRITE {
            continue;
        }
        let Some(slice) = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size) else {
            continue;
        };
        let Some(spr) = parse_sprite(slice, sf.big_endian, unity_ver) else {
            continue;
        };
        let (tex_path_id, rect, atlas_uvt) = if spr.texture_path_id != 0 {
            (spr.texture_path_id, spr.rect, None)
        } else if let Some(key) = spr.render_data_key {
            let Some(&(tid, r, uvt)) = atlas_map.get(&key) else {
                continue;
            };
            (tid, r, Some(uvt))
        } else {
            continue;
        };
        let Some(&(tw, th)) = tex_dims.get(&tex_path_id) else {
            continue;
        };
        let Some((x, y, cw, ch)) = sprite_pixel_rect(rect, tw, th) else {
            continue;
        };
        let mesh_triangles =
            build_sprite_local_triangles(spr.mesh.as_ref(), atlas_uvt, x, y, tw, th);
        sprites.push(DecodedSprite {
            path_id: obj.path_id,
            name: spr.name,
            texture_path_id: tex_path_id,
            x,
            y,
            width: cw,
            height: ch,
            mesh_triangles,
        });
    }
    let meshes: Vec<DecodedMesh> = sf
        .objects
        .par_iter()
        .filter(|o| o.class_id == CLASS_ID_MESH || o.class_id == CLASS_ID_TEXT_ASSET)
        .filter_map(|obj| {
            let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
            if obj.class_id == CLASS_ID_MESH {
                decode_mesh(obj.path_id, slice, sf.big_endian, unity_ver, res_map)
            } else {
                decode_ezfastbin_mesh(obj.path_id, slice, sf.big_endian)
            }
        })
        .collect();

    Ok((textures, sprites, meshes))
}

pub fn extract_serialized_bytes(
    data: &[u8],
    _serialized_name: &str,
    res_map: &HashMap<String, &[u8]>,
    out_dir: &Path,
    fallback_version: &str,
) -> Vec<PathBuf> {
    let mut saved = Vec::new();
    let Some(sf) = parse_serialized_file(data, fallback_version) else {
        return saved;
    };
    let unity_ver = parse_unity_version(&sf.unity_version);
    let has_sprites = sf.objects.iter().any(|o| o.class_id == CLASS_ID_SPRITE);
    let _ = fs::create_dir_all(out_dir);

    let tex_objs: Vec<&ObjectEntry> = sf
        .objects
        .iter()
        .filter(|o| o.class_id == CLASS_ID_TEXTURE2D)
        .collect();
    let tex_results: Vec<(i64, Option<RgbaImage>, Option<PathBuf>)> = tex_objs
        .par_iter()
        .filter_map(|obj| {
            let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
            let mut r = BinReader::new(slice, sf.big_endian);
            let name = r.read_aligned_string()?;
            let safe_name = sanitize_filename(&name);
            let out = out_dir.join(format!("{safe_name}_{}.png", obj.path_id));
            let exists = out.exists();
            if exists && !has_sprites {
                return None;
            }
            let (_, img) = decode_texture2d(slice, sf.big_endian, unity_ver, res_map)?;
            let saved_path = if !exists && save_png_if_absent(&img, &out) {
                Some(out)
            } else {
                None
            };
            let kept_img = if has_sprites { Some(img) } else { None };
            Some((obj.path_id, kept_img, saved_path))
        })
        .collect();

    let mut textures: HashMap<i64, RgbaImage> = HashMap::new();
    for (path_id, img_opt, path_opt) in tex_results {
        if let Some(p) = path_opt {
            saved.push(p);
        }
        if let Some(img) = img_opt {
            textures.insert(path_id, img);
        }
    }

    if has_sprites {
        let mut atlas_map: SpriteAtlasMap = HashMap::new();
        for obj in &sf.objects {
            if obj.class_id == CLASS_ID_SPRITE_ATLAS {
                if let Some(slice) = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size) {
                    if let Some(m) = parse_sprite_atlas(slice, sf.big_endian, unity_ver) {
                        atlas_map.extend(m);
                    }
                }
            }
        }
        let spr_objs: Vec<&ObjectEntry> = sf
            .objects
            .iter()
            .filter(|o| o.class_id == CLASS_ID_SPRITE)
            .collect();
        let spr_saved: Vec<PathBuf> = spr_objs
            .par_iter()
            .filter_map(|obj| {
                let slice = sf.data.get(obj.byte_start..obj.byte_start + obj.byte_size)?;
                let spr = parse_sprite(slice, sf.big_endian, unity_ver)?;
                let (tex_path_id, rect, atlas_uvt) = if spr.texture_path_id != 0 {
                    (spr.texture_path_id, spr.rect, None)
                } else {
                    let key = spr.render_data_key?;
                    let &(tid, r, uvt) = atlas_map.get(&key)?;
                    (tid, r, Some(uvt))
                };
                let tex = textures.get(&tex_path_id)?;
                let (x, y, cw, ch) = sprite_pixel_rect(rect, tex.width(), tex.height())?;
                let mesh_triangles = build_sprite_local_triangles(
                    spr.mesh.as_ref(),
                    atlas_uvt,
                    x,
                    y,
                    tex.width(),
                    tex.height(),
                );
                let safe_name = sanitize_filename(&spr.name);
                let out = out_dir.join(format!("{safe_name}_{}.png", obj.path_id));
                let cropped = crop_sprite_rgba(
                    tex,
                    x,
                    y,
                    cw,
                    ch,
                    mesh_triangles.as_deref(),
                )?;
                if save_png_if_absent(&cropped, &out) {
                    Some(out)
                } else {
                    None
                }
            })
            .collect();
        saved.extend(spr_saved);
    }
    saved
}
