// 图片编码：把 RGB 图像按指定格式写出，并提供白底平铺。
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder, RgbImage};

use crate::config::OutputFormat;
use crate::error::{AppError, Result};

/// 把任意动态图像按其 alpha 平铺到白底，返回 RGB 图像。
pub fn flatten_white(img: &image::DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut out = RgbImage::new(width, height);

    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = pixel[3] as u32;
        let inverse = 255 - alpha;
        let blend = |channel: u8| -> u8 { ((channel as u32 * alpha + 255 * inverse) / 255) as u8 };
        out.put_pixel(x, y, image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]));
    }

    out
}

/// 按指定格式与质量把 RGB 图像编码到目标路径。
pub fn encode_image(img: &RgbImage, format: OutputFormat, quality: u8, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let file = File::create(path).map_err(|e| AppError::Encode(format!("无法创建 {}: {e}", path.display())))?;
    let writer = BufWriter::new(file);
    let (width, height) = img.dimensions();
    let raw = img.as_raw();
    let encode_err = |e: image::ImageError| AppError::Encode(e.to_string());

    match format {
        OutputFormat::Png => PngEncoder::new(writer)
            .write_image(raw, width, height, ExtendedColorType::Rgb8)
            .map_err(encode_err),
        OutputFormat::Jpg => {
            let encoder = JpegEncoder::new_with_quality(writer, quality.clamp(1, 100));
            encoder
                .write_image(raw, width, height, ExtendedColorType::Rgb8)
                .map_err(encode_err)
        }
        OutputFormat::Webp => WebPEncoder::new_lossless(writer)
            .write_image(raw, width, height, ExtendedColorType::Rgb8)
            .map_err(encode_err),
    }
}
