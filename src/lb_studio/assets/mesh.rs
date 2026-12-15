use std::collections::HashMap;
use std::path::Path;

use super::BinReader;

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

pub(super) fn channel_elem_size(fmt: u8) -> usize {
    match fmt {
        0 | 10 | 11 => 4, // Float32, UInt32, SInt32
        1 | 4 | 5 | 8 | 9 => 2, // Float16, UNorm16, SNorm16, UInt16, SInt16
        2 | 3 | 6 | 7 => 1, // UNorm8, SNorm8, UInt8, SInt8
        _ => 4,
    }
}

pub(super) fn read_channel_f32(buf: &[u8], off: usize, fmt: u8, big_endian: bool) -> Option<f32> {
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

pub(super) fn decode_ezfastbin_mesh(path_id: i64, obj_data: &[u8], big_endian: bool) -> Option<DecodedMesh> {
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

pub(super) fn decode_mesh(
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
