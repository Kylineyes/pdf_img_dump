// 命名规则单元测试。
use std::path::{Path, PathBuf};

use pdf_img_dump::naming::{file_output_dir, image_filename, pad_width};

#[test]
fn pad_width_zero_returns_one() {
    assert_eq!(pad_width(0), 1);
}

#[test]
fn pad_width_counts_digits() {
    assert_eq!(pad_width(1), 1);
    assert_eq!(pad_width(9), 1);
    assert_eq!(pad_width(10), 2);
    assert_eq!(pad_width(99), 2);
    assert_eq!(pad_width(100), 3);
    assert_eq!(pad_width(1234), 4);
}

#[test]
fn image_filename_pads_index() {
    assert_eq!(image_filename("doc", 1, 1, "png"), "doc_1.png");
    assert_eq!(image_filename("doc", 5, 2, "jpg"), "doc_05.jpg");
    assert_eq!(image_filename("doc", 12, 3, "webp"), "doc_012.webp");
}

#[test]
fn file_output_dir_follows_multiple_flag() {
    let base = Path::new("output");
    assert_eq!(file_output_dir(base, "doc", false), PathBuf::from("output"));
    assert_eq!(file_output_dir(base, "doc", true), PathBuf::from("output/doc"));
}
