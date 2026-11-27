// 300dpi 元数据写入：给 PNG 追加 pHYs 块，给 JPEG 修正 JFIF 密度。
use std::fs;
use std::path::Path;

use crate::error::Result;

/// PNG 文件签名。
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// 计算标准 CRC-32（PNG 使用该多项式）。
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// 把 dpi 写入 PNG 的 pHYs 块（单位：像素/米）。
pub fn write_dpi_png(path: &Path, dpi: u32) -> Result<()> {
    let mut data = fs::read(path)?;
    if data.len() < PNG_SIGNATURE.len() || data[..PNG_SIGNATURE.len()] != PNG_SIGNATURE {
        return Ok(());
    }

    let pixels_per_meter = (((dpi as f64) / 0.0254).round()) as u32;

    let mut insert_at: Option<usize> = None;
    let mut position = PNG_SIGNATURE.len();
    while position + 12 <= data.len() {
        let length = u32::from_be_bytes([
            data[position],
            data[position + 1],
            data[position + 2],
            data[position + 3],
        ]) as usize;
        let chunk_type = &data[position + 4..position + 8];

        if chunk_type == b"pHYs" {
            // 已存在物理分辨率块，原位改写即可。
            let payload = position + 8;
            if payload + 9 <= data.len() {
                data[payload..payload + 4].copy_from_slice(&pixels_per_meter.to_be_bytes());
                data[payload + 4..payload + 8].copy_from_slice(&pixels_per_meter.to_be_bytes());
                data[payload + 8] = 1;
                let crc = crc32(&data[position + 4..payload + 9]);
                data[payload + 9..payload + 13].copy_from_slice(&crc.to_be_bytes());
            }
            fs::write(path, data)?;
            return Ok(());
        }

        if chunk_type == b"IHDR" {
            insert_at = Some(position + 12 + length);
        }

        position += 12 + length;
    }

    let insert_at = match insert_at {
        Some(value) => value,
        None => return Ok(()),
    };

    let mut chunk: Vec<u8> = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&pixels_per_meter.to_be_bytes());
    chunk.extend_from_slice(&pixels_per_meter.to_be_bytes());
    chunk.push(1u8);
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());

    data.splice(insert_at..insert_at, chunk);
    fs::write(path, data)?;
    Ok(())
}

/// 把 dpi 写入 JPEG 已有的 JFIF 段密度字段（单位：英寸）。
pub fn write_dpi_jpeg(path: &Path, dpi: u32) -> Result<()> {
    let mut data = fs::read(path)?;
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Ok(());
    }

    let density = dpi.min(u16::MAX as u32) as u16;
    let mut position = 2usize;
    while position + 4 <= data.len() {
        if data[position] != 0xFF {
            break;
        }
        let marker = data[position + 1];
        if marker == 0xFF {
            position += 1;
            continue;
        }
        if marker == 0xDA {
            // 进入扫描数据，之后不再有头部段。
            break;
        }
        let segment_length = u16::from_be_bytes([data[position + 2], data[position + 3]]) as usize;
        let segment_end = position + 2 + segment_length;
        if segment_end > data.len() {
            break;
        }

        if marker == 0xE0 && segment_length >= 16 {
            let payload = position + 4;
            if data.get(payload..payload + 5) == Some(&b"JFIF\0"[..]) {
                data[payload + 7] = 1; // 密度单位为每英寸点数
                data[payload + 8..payload + 10].copy_from_slice(&density.to_be_bytes());
                data[payload + 10..payload + 12].copy_from_slice(&density.to_be_bytes());
                fs::write(path, data)?;
                return Ok(());
            }
        }

        position = segment_end;
    }

    Ok(())
}
