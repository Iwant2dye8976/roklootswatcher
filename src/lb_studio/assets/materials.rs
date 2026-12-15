use super::{parse_serialized_file, parse_unity_version, BinReader, CLASS_ID_MATERIAL};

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

pub(super) fn decode_text_asset(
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
