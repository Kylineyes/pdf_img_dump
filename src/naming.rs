// 命名规则：序号补零与输出目录布局。
use std::path::{Path, PathBuf};

/// 计算补零宽度：count 为 0 时返回 1，否则返回 count 的十进制位数。
pub fn pad_width(count: usize) -> usize {
    if count == 0 {
        return 1;
    }

    let mut digits = 0usize;
    let mut value = count;
    while value > 0 {
        digits += 1;
        value /= 10;
    }
    digits
}

/// 生成 {stem}_{补零序号}.{ext} 形式的图片文件名。
pub fn image_filename(stem: &str, index: usize, width: usize, ext: &str) -> String {
    format!("{stem}_{index:0width$}.{ext}", width = width)
}

/// 计算某个 PDF 的输出目录：多文件时写入 base/stem，单文件时直接用 base。
pub fn file_output_dir(base: &Path, stem: &str, multiple: bool) -> PathBuf {
    if multiple { base.join(stem) } else { base.to_path_buf() }
}
