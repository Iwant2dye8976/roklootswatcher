use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkelBone {
    pub index: usize,
    pub name: String,
    pub parent_index: i32,
    pub rotation: f32,
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub shear_x: f32,
    pub shear_y: f32,
    pub length: f32,
    pub float_offset: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkelSummary {
    pub version: String,
    pub hash: String,
    pub width: f32,
    pub height: f32,
    pub width_offset: usize,
    pub fps: Option<f32>,
    pub fps_offset: Option<usize>,
    pub images_path: Option<String>,
    pub bones: Vec<SkelBone>,
}

struct SkelReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SkelReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_bool(&mut self) -> Option<bool> {
        Some(self.read_u8()? != 0)
    }

    fn read_i32_be(&mut self) -> Option<i32> {
        let b: [u8; 4] = self.data.get(self.pos..self.pos + 4)?.try_into().ok()?;
        self.pos += 4;
        Some(i32::from_be_bytes(b))
    }

    fn read_f32_be(&mut self) -> Option<f32> {
        let b: [u8; 4] = self.data.get(self.pos..self.pos + 4)?.try_into().ok()?;
        self.pos += 4;
        Some(f32::from_be_bytes(b))
    }

    fn read_varint(&mut self, optimize_positive: bool) -> Option<i32> {
        let mut res = 0u32;
        let mut shift = 0u32;
        loop {
            let byte = self.read_u8()? as u32;
            res |= (byte & 0x7F) << shift;
            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
            if shift >= 35 {
                return None;
            }
        }
        if optimize_positive {
            Some(res as i32)
        } else {
            Some(((res >> 1) as i32) ^ -((res & 1) as i32))
        }
    }

    fn read_string(&mut self) -> Option<Option<String>> {
        let len = self.read_varint(true)?;
        if len <= 0 {
            return Some(None);
        }
        if len == 1 {
            return Some(Some(String::new()));
        }
        let byte_len = (len - 1) as usize;
        let slice = self.data.get(self.pos..self.pos.checked_add(byte_len)?)?;
        self.pos += byte_len;
        Some(Some(String::from_utf8_lossy(slice).into_owned()))
    }
}

fn is_spine_38_or_newer(version: &str) -> bool {
    let mut parts = version.split('.');
    let major = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    (major, minor) >= (3, 8)
}

/// Parses Spine binary `.skel` header and bones (supporting Spine 3.6–3.8+ layouts).
pub fn parse_skel_summary(bytes: &[u8]) -> Option<SkelSummary> {
    let mut r = SkelReader::new(bytes);
    let hash = r.read_string()?.unwrap_or_default();
    let version = r.read_string()?.unwrap_or_default();
    if version.is_empty() || !version.chars().next()?.is_ascii_digit() {
        return None;
    }

    let v38 = is_spine_38_or_newer(&version);
    if v38 {
        let _x = r.read_f32_be()?;
        let _y = r.read_f32_be()?;
    }
    let width_offset = r.pos;
    let width = r.read_f32_be()?;
    let height = r.read_f32_be()?;
    let nonessential = r.read_bool()?;

    let mut fps = None;
    let mut fps_offset = None;
    let mut images_path = None;
    if nonessential {
        fps_offset = Some(r.pos);
        fps = Some(r.read_f32_be()?);
        images_path = r.read_string()?;
        if v38 {
            let _audio_path = r.read_string()?;
        }
    }

    let bone_count = r.read_varint(true)?.max(0) as usize;
    if bone_count > 4096 {
        return None;
    }
    let mut bones = Vec::with_capacity(bone_count);
    for i in 0..bone_count {
        let name = r.read_string()?.unwrap_or_else(|| format!("bone_{i}"));
        let parent_index = if i == 0 { -1 } else { r.read_varint(true)? };
        let float_offset = r.pos;
        let rotation = r.read_f32_be()?;
        let x = r.read_f32_be()?;
        let y = r.read_f32_be()?;
        let scale_x = r.read_f32_be()?;
        let scale_y = r.read_f32_be()?;
        let shear_x = r.read_f32_be()?;
        let shear_y = r.read_f32_be()?;
        let length = r.read_f32_be()?;
        let _transform_mode = r.read_varint(true)?;
        if v38 {
            let _skin_required = r.read_bool()?;
        }
        if nonessential {
            let _color = r.read_i32_be()?;
        }
        bones.push(SkelBone {
            index: i,
            name,
            parent_index,
            rotation,
            x,
            y,
            scale_x,
            scale_y,
            shear_x,
            shear_y,
            length,
            float_offset,
        });
    }

    Some(SkelSummary {
        version,
        hash,
        width,
        height,
        width_offset,
        fps,
        fps_offset,
        images_path,
        bones,
    })
}

/// Applies big-endian `f32` edits at the given byte offsets in a Spine `.skel` buffer.
pub fn apply_skel_edits(orig: &[u8], edits: &[(usize, f32)]) -> Result<Vec<u8>, String> {
    let mut out = orig.to_vec();
    for &(off, val) in edits {
        let end = off
            .checked_add(4)
            .ok_or_else(|| "Skel float offset overflow".to_string())?;
        if end > out.len() {
            return Err(format!("Skel float offset {off} out of bounds ({})", out.len()));
        }
        out[off..end].copy_from_slice(&val.to_be_bytes());
    }
    Ok(out)
}
