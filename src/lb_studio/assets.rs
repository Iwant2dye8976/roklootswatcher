use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageBuffer, RgbaImage};
use rayon::prelude::*;

const CLASS_ID_TEXTURE2D: i32 = 28;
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
    let rgba = decode_pixels(&image_data, width, height, texture_format)?;
    let img: RgbaImage = ImageBuffer::from_raw(width, height, rgba)?;
    Some((name, DynamicImage::ImageRgba8(img).flipv().to_rgba8()))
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

struct SpriteInfo {
    name: String,
    rect: (f32, f32, f32, f32),
    render_data_key: Option<[u8; 24]>,
    texture_path_id: i64,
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
    Some(SpriteInfo {
        name,
        rect: (rx, ry, rw, rh),
        render_data_key,
        texture_path_id: tex_path_id,
    })
}

type SpriteAtlasMap = HashMap<[u8; 24], (i64, (f32, f32, f32, f32))>;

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
        r.read_bytes(16)?;
        let _ = r.read_f32()?;
        let _ = r.read_u32()?;
        if unity_ver >= (2020, 2, 0) {
            let sec_count = r.read_i32()? as usize;
            for _ in 0..sec_count {
                r.read_bytes(12)?;
                r.read_aligned_string()?;
            }
        }
        map.insert(key, (tex_path_id, (rx, ry, rw, rh)));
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
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::Sub);
    img.write_with_encoder(encoder).is_ok()
}

pub fn save_png_if_absent(img: &RgbaImage, out: &Path) -> bool {
    let Ok(file) = OpenOptions::new().write(true).create_new(true).open(out) else {
        return false;
    };
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::Sub);
    img.write_with_encoder(encoder).is_ok()
}

pub fn encode_png_fast(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut buf, CompressionType::Fast, FilterType::Sub);
    img.write_with_encoder(encoder).map_err(|e| e.to_string())?;
    Ok(buf)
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
}

pub fn inspect_serialized_bytes(
    data: &[u8],
    serialized_name: &str,
    res_map: &HashMap<String, &[u8]>,
    fallback_version: &str,
) -> Result<(Vec<DecodedTexture>, Vec<DecodedSprite>), String> {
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
        let (tex_path_id, rect) = if spr.texture_path_id != 0 {
            (spr.texture_path_id, spr.rect)
        } else if let Some(key) = spr.render_data_key {
            let Some(&entry) = atlas_map.get(&key) else {
                continue;
            };
            entry
        } else {
            continue;
        };
        let Some(&(tw, th)) = tex_dims.get(&tex_path_id) else {
            continue;
        };
        let (rx, ry, rw, rh) = rect;
        let x = rx.max(0.0) as u32;
        let w = rw.max(1.0) as u32;
        let h = rh.max(1.0) as u32;
        let y = th.saturating_sub((ry + rh).max(0.0) as u32);
        let cw = w.min(tw.saturating_sub(x));
        let ch = h.min(th.saturating_sub(y));
        if cw == 0 || ch == 0 {
            continue;
        }
        sprites.push(DecodedSprite {
            path_id: obj.path_id,
            name: spr.name,
            texture_path_id: tex_path_id,
            x,
            y,
            width: cw,
            height: ch,
        });
    }
    Ok((textures, sprites))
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
                let (tex_path_id, rect) = if spr.texture_path_id != 0 {
                    (spr.texture_path_id, spr.rect)
                } else {
                    let key = spr.render_data_key?;
                    *atlas_map.get(&key)?
                };
                let tex = textures.get(&tex_path_id)?;
                let (rx, ry, rw, rh) = rect;
                let x = rx.max(0.0) as u32;
                let w = rw.max(1.0) as u32;
                let h = rh.max(1.0) as u32;
                let y = tex.height().saturating_sub((ry + rh).max(0.0) as u32);
                let cw = w.min(tex.width().saturating_sub(x));
                let ch = h.min(tex.height().saturating_sub(y));
                if cw == 0 || ch == 0 {
                    return None;
                }
                let safe_name = sanitize_filename(&spr.name);
                let out = out_dir.join(format!("{safe_name}_{}.png", obj.path_id));
                let cropped = image::imageops::crop_imm(tex, x, y, cw, ch).to_image();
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
