// tests/extract.rs —— extract 模式的原始编码判定与边界行为测试。

use pdf_img_dump::config::ConvertOptions;
use pdf_img_dump::error::AppError;
use pdf_img_dump::extract::{RawImageFormat, classify_raw_image, extract_file};
use pdf_img_dump::progress::Reporter;

/// 构造 `/Filter` 链名称列表。
fn filters(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// JPEG 流的字节头。
const JPEG_HEAD: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

/// JPEG 2000 裸码流字节头。
const J2K_HEAD: [u8; 4] = [0xFF, 0x4F, 0xFF, 0x51];

/// JPEG 2000 容器（JP2）签名。
const JP2_HEAD: [u8; 12] = [0x00, 0x00, 0x00, 0x0C, 0x6A, 0x50, 0x20, 0x20, 0x0D, 0x0A, 0x87, 0x0A];

/// PNG 签名。
const PNG_HEAD: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// DCTDecode 滤镜加 JPEG 签名应保留原始编码为 jpg。
#[test]
fn dctdecode_keeps_jpeg_stream() {
    let format = classify_raw_image(&JPEG_HEAD, &filters(&["DCTDecode"]));

    assert_eq!(format, Some(RawImageFormat::Jpeg));
    assert_eq!(format.map(RawImageFormat::ext), Some("jpg"));
}

/// JPXDecode 滤镜加 JP2 或裸码流签名应保留为 jp2。
#[test]
fn jpxdecode_keeps_jpeg2000_stream() {
    assert_eq!(
        classify_raw_image(&JP2_HEAD, &filters(&["JPXDecode"])),
        Some(RawImageFormat::Jpeg2000)
    );
    assert_eq!(
        classify_raw_image(&J2K_HEAD, &filters(&["JPXDecode"])),
        Some(RawImageFormat::Jpeg2000)
    );
    assert_eq!(RawImageFormat::Jpeg2000.ext(), "jp2");
}

/// 滤镜声明与字节签名冲突时不得直接落盘，交给解码重编码分支。
#[test]
fn filter_and_signature_mismatch_falls_back() {
    assert_eq!(classify_raw_image(&PNG_HEAD, &filters(&["DCTDecode"])), None);
    assert_eq!(classify_raw_image(&JPEG_HEAD, &filters(&["JPXDecode"])), None);
}

/// FlateDecode 等不可直接落盘的滤波链必须回退。
#[test]
fn flate_and_multi_filter_chains_fall_back() {
    let deflate_bytes = [0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xFF];

    assert_eq!(classify_raw_image(&deflate_bytes, &filters(&["FlateDecode"])), None);
    assert_eq!(
        classify_raw_image(&JPEG_HEAD, &filters(&["DCTDecode", "FlateDecode"])),
        None
    );
    assert_eq!(classify_raw_image(&deflate_bytes, &filters(&["CCITTFaxDecode"])), None);
}

/// 空原始流回退到解码重编码。
#[test]
fn empty_raw_stream_falls_back() {
    assert_eq!(classify_raw_image(&[], &filters(&["DCTDecode"])), None);
}

/// 滤镜信息缺失时按字节签名兜底识别。
#[test]
fn signature_detection_without_filters() {
    assert_eq!(classify_raw_image(&PNG_HEAD, &filters(&[])), Some(RawImageFormat::Png));
    assert_eq!(
        classify_raw_image(&JPEG_HEAD, &filters(&[])),
        Some(RawImageFormat::Jpeg)
    );
    assert_eq!(classify_raw_image(b"not an image", &filters(&[])), None);
}

/// 扩展名映射。
#[test]
fn raw_format_extensions() {
    assert_eq!(RawImageFormat::Jpeg.ext(), "jpg");
    assert_eq!(RawImageFormat::Jpeg2000.ext(), "jp2");
    assert_eq!(RawImageFormat::Png.ext(), "png");
}

/// 输入路径不存在时先返回 InputNotFound，不触碰 pdfium 动态库。
#[test]
fn missing_input_reports_input_not_found() {
    let missing = std::env::temp_dir().join("pdf_img_dump_不存在的样本.pdf");
    let out_dir = std::env::temp_dir().join("pdf_img_dump_extract_out");
    let opts = ConvertOptions::default();
    let reporter = Reporter::new(0);

    let result = extract_file(&missing, None, &opts, &out_dir, &reporter);

    assert!(matches!(result, Err(AppError::InputNotFound(_))));
}
