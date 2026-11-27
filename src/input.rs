// 输入解析：把文件或目录按 glob 规则解析为排序去重后的 PDF 路径列表。
use std::path::{Path, PathBuf};

use crate::error::{AppError, Result};

/// 判断路径扩展名是否（不区分大小写）为 pdf。
fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// 解析输入路径。
///
/// - 输入是文件：扩展名不区分大小写等于 pdf 才返回，否则报参数错误。
/// - 输入是目录：按 pattern 做 glob 匹配，recursive 为真时加 ** 前缀递归匹配。
/// - 结果按完整路径字典序排序并去重；空结果报未匹配错误。
pub fn resolve_inputs(input: &Path, pattern: &str, recursive: bool) -> Result<Vec<PathBuf>> {
    if !input.exists() {
        return Err(AppError::InputNotFound(input.to_path_buf()));
    }

    if input.is_file() {
        if is_pdf(input) {
            return Ok(vec![input.to_path_buf()]);
        }
        return Err(AppError::Arg(format!("输入文件不是 PDF: {}", input.display())));
    }

    if !input.is_dir() {
        return Err(AppError::InputNotFound(input.to_path_buf()));
    }

    let glob_pattern = if recursive {
        format!("**/{pattern}")
    } else {
        pattern.to_string()
    };
    let joined = input.join(glob_pattern);
    // glob 在 Windows 上同样接受正斜杠，统一转换避免反斜杠被当成转义。
    let glob_text = joined.to_string_lossy().replace('\\', "/");

    let mut paths: Vec<PathBuf> = Vec::new();
    let entries = glob::glob(&glob_text).map_err(|e| AppError::Arg(format!("glob 模式无效: {e}")))?;
    for entry in entries {
        match entry {
            Ok(path) => {
                if path.is_file() && is_pdf(&path) {
                    paths.push(path);
                }
            }
            Err(e) => return Err(AppError::Arg(format!("glob 遍历失败: {e}"))),
        }
    }

    paths.sort();
    paths.dedup();

    if paths.is_empty() {
        return Err(AppError::NoMatches(input.to_path_buf()));
    }

    Ok(paths)
}
