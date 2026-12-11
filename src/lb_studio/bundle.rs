use std::io::Cursor;

pub const UNITYFS_MAGIC: &[u8; 8] = b"UnityFS\0";

#[derive(Debug, Clone)]
pub struct BundleHeader {
    pub format: u32,
    pub player_version: String,
    pub engine_version: String,
    pub size: i64,
    pub compressed_size: u32,
    pub uncompressed_size: u32,
    pub flags: u32,
    pub blocks_info_offset: usize,
}

#[derive(Debug, Clone)]
pub struct BlockInfo {
    pub uncompressed_size: u32,
    pub compressed_size: u32,
    pub flags: u16,
}

#[derive(Debug, Clone)]
pub struct DirectoryInfo {
    pub offset: i64,
    pub size: i64,
    pub flags: u32,
    pub path: String,
}

#[derive(Debug)]
pub struct ParsedBundle {
    pub header: BundleHeader,
    pub nodes: Vec<DirectoryInfo>,
    pub decompressed_data: Vec<u8>,
}

fn read_u16_be(buf: &[u8], off: &mut usize) -> Option<u16> {
    let bytes: [u8; 2] = buf.get(*off..*off + 2)?.try_into().ok()?;
    *off += 2;
    Some(u16::from_be_bytes(bytes))
}

fn read_u32_be(buf: &[u8], off: &mut usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(*off..*off + 4)?.try_into().ok()?;
    *off += 4;
    Some(u32::from_be_bytes(bytes))
}

fn read_i64_be(buf: &[u8], off: &mut usize) -> Option<i64> {
    let bytes: [u8; 8] = buf.get(*off..*off + 8)?.try_into().ok()?;
    *off += 8;
    Some(i64::from_be_bytes(bytes))
}

fn read_cstring(buf: &[u8], off: &mut usize) -> String {
    let slice = &buf[*off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let s = String::from_utf8_lossy(&slice[..end]).into_owned();
    *off += if end < slice.len() { end + 1 } else { slice.len() };
    s
}

fn engine_version_ge(ver_str: &str, target: (u32, u32, u32)) -> bool {
    let mut parts = ver_str.split('.');
    let Some(major) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    let Some(minor) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    let Some(patch_str) = parts.next() else {
        return false;
    };
    let patch_digits: String = patch_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let Ok(patch) = patch_digits.parse::<u32>() else {
        return false;
    };
    (major, minor, patch) >= target
}

fn decompress_lz4(data: &[u8], uncompressed_size: usize) -> Result<Vec<u8>, String> {
    lz4_flex::block::decompress(data, uncompressed_size).map_err(|e| e.to_string())
}

fn decompress_lzma_unity(data: &[u8], uncompressed_size: usize) -> Result<Vec<u8>, String> {
    if data.len() < 5 {
        return Err("LZMA stream too short".to_string());
    }
    let mut cursor = Cursor::new(data);
    let mut out = Vec::with_capacity(uncompressed_size);
    let options = lzma_rs::decompress::Options {
        unpacked_size: lzma_rs::decompress::UnpackedSize::UseProvided(Some(
            uncompressed_size as u64,
        )),
        ..Default::default()
    };
    lzma_rs::lzma_decompress_with_options(&mut cursor, &mut out, &options)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn decompress_blocks_info(
    blob: &[u8],
    comp_flag: u32,
    uncompressed_size: usize,
) -> Result<Vec<u8>, String> {
    match comp_flag {
        0 => Ok(blob[..uncompressed_size.min(blob.len())].to_vec()),
        1 => decompress_lzma_unity(blob, uncompressed_size),
        2 | 3 => decompress_lz4(blob, uncompressed_size),
        _ => Err(format!("Unsupported blocksInfo compression flag: {comp_flag}")),
    }
}

fn parse_header(buf: &[u8], start: usize) -> Option<BundleHeader> {
    if start + 50 > buf.len() || buf.get(start..start + 8)? != UNITYFS_MAGIC {
        return None;
    }
    let mut i = start + 8;
    let fmt = read_u32_be(buf, &mut i)?;
    let player_ver = read_cstring(buf, &mut i);
    let engine_ver = read_cstring(buf, &mut i);
    let size = read_i64_be(buf, &mut i)?;
    let csz = read_u32_be(buf, &mut i)?;
    let usz = read_u32_be(buf, &mut i)?;
    let flags = read_u32_be(buf, &mut i)?;
    let header_end = i - start;
    let needs_align = fmt >= 7 || engine_version_ge(&engine_ver, (2019, 4, 15));
    let blocks_info_offset = if needs_align {
        (header_end + 15) & !15
    } else {
        header_end
    };

    Some(BundleHeader {
        format: fmt,
        player_version: player_ver,
        engine_version: engine_ver,
        size,
        compressed_size: csz,
        uncompressed_size: usz,
        flags,
        blocks_info_offset,
    })
}

fn parse_blocks_info(
    buf: &[u8],
    header: &BundleHeader,
    bundle_start: usize,
) -> Option<(Vec<BlockInfo>, Vec<DirectoryInfo>)> {
    let bi_start = if (header.flags & 0x80) != 0 {
        let end_off = bundle_start as i64 + header.size - header.compressed_size as i64;
        if end_off < 0 {
            return None;
        }
        end_off as usize
    } else {
        bundle_start + header.blocks_info_offset
    };

    let csz = header.compressed_size as usize;
    let usz = header.uncompressed_size as usize;
    let compressed_blob = buf.get(bi_start..bi_start.checked_add(csz)?)?;
    let decompressed = decompress_blocks_info(compressed_blob, header.flags & 0x3F, usz).ok()?;
    if decompressed.len() < 20 {
        return None;
    }

    let mut off = 16;
    let blocks_count = read_u32_be(&decompressed, &mut off)? as usize;
    if blocks_count > 1_000_000 || off + blocks_count * 10 > decompressed.len() {
        return None;
    }
    let mut blocks = Vec::with_capacity(blocks_count);
    for _ in 0..blocks_count {
        blocks.push(BlockInfo {
            uncompressed_size: read_u32_be(&decompressed, &mut off)?,
            compressed_size: read_u32_be(&decompressed, &mut off)?,
            flags: read_u16_be(&decompressed, &mut off)?,
        });
    }

    let nodes_count = read_u32_be(&decompressed, &mut off)? as usize;
    if nodes_count > 1_000_000 || off + nodes_count * 21 > decompressed.len() {
        return None;
    }
    let mut nodes = Vec::with_capacity(nodes_count);
    for _ in 0..nodes_count {
        nodes.push(DirectoryInfo {
            offset: read_i64_be(&decompressed, &mut off)?,
            size: read_i64_be(&decompressed, &mut off)?,
            flags: read_u32_be(&decompressed, &mut off)?,
            path: read_cstring(&decompressed, &mut off),
        });
    }
    Some((blocks, nodes))
}

fn decompress_data_block(buf: &[u8], block: &BlockInfo, block_start: usize) -> Option<Vec<u8>> {
    let payload = buf.get(block_start..block_start.checked_add(block.compressed_size as usize)?)?;
    let usz = block.uncompressed_size as usize;
    match block.flags & 0x3F {
        0 => Some(payload[..usz.min(payload.len())].to_vec()),
        1 => decompress_lzma_unity(payload, usz).ok(),
        2 | 3 => decompress_lz4(payload, usz).ok(),
        _ => None,
    }
}

pub fn try_parse_bundle(buf: &[u8], start: usize) -> Option<ParsedBundle> {
    let header = parse_header(buf, start)?;
    let (blocks, nodes) = parse_blocks_info(buf, &header, start)?;
    let mut data_start = if (header.flags & 0x80) != 0 {
        header.blocks_info_offset
    } else {
        header.blocks_info_offset + header.compressed_size as usize
    };
    if (header.flags & 0x200) != 0 {
        data_start = (data_start + 15) & !15;
    }
    data_start += start;

    let total_uncompressed: usize = blocks.iter().map(|b| b.uncompressed_size as usize).sum();
    let mut decompressed_data = Vec::with_capacity(total_uncompressed);
    let mut cursor = data_start;
    for blk in &blocks {
        let chunk = decompress_data_block(buf, blk, cursor)?;
        decompressed_data.extend_from_slice(&chunk);
        cursor += blk.compressed_size as usize;
    }
    Some(ParsedBundle {
        header,
        nodes,
        decompressed_data,
    })
}

pub fn find_bundle_starts(buf: &[u8]) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut pos = 0;
    while pos + UNITYFS_MAGIC.len() <= buf.len() {
        if let Some(found) = buf[pos..]
            .windows(UNITYFS_MAGIC.len())
            .position(|w| w == UNITYFS_MAGIC)
        {
            let abs_pos = pos + found;
            positions.push(abs_pos);
            pos = abs_pos + 1;
        } else {
            break;
        }
    }
    let non_zero: Vec<usize> = positions.iter().copied().filter(|&p| p > 0).collect();
    if non_zero.is_empty() {
        positions
    } else {
        non_zero
    }
}
