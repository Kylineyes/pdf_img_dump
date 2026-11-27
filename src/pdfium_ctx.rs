// pdfium 动态库定位与进程内单例。
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pdfium_render::prelude::Pdfium;

use crate::error::{AppError, Result};

/// 相对工程根部的动态库候选路径。
const RELATIVE_CANDIDATES: [&str; 5] = [
    "vendor/pdfium/bin/pdfium.dll",
    "vendor/pdfium/bin/libpdfium.so",
    "vendor/pdfium/bin/libpdfium.dylib",
    "vendor/pdfium/lib/pdfium.dll",
    "vendor/pdfium/lib/libpdfium.so",
];

/// 查找 pdfium 动态库路径。
///
/// 依次检查环境变量 PDFIUM_DYNAMIC_LIB_PATH、编译期工程根下的 vendor 目录、
/// 以及当前工作目录下的 vendor 目录。
pub fn pdfium_library_path() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    for base in [manifest, Path::new(".")] {
        for relative in RELATIVE_CANDIDATES {
            let candidate = base.join(relative);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// 进程内唯一 Pdfium 实例；初始化失败时缓存错误信息以便重复报告。
static PDFIUM: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();

/// 返回进程内单例 Pdfium 引用。
///
/// 优先按 pdfium_library_path 绑定动态库，失败再尝试系统库。
pub fn pdfium() -> Result<&'static Pdfium> {
    let cell = PDFIUM.get_or_init(|| {
        let bindings = match pdfium_library_path() {
            Some(path) => Pdfium::bind_to_library(&path).or_else(|_| Pdfium::bind_to_system_library()),
            None => Pdfium::bind_to_system_library(),
        };
        bindings.map(Pdfium::new).map_err(|e| e.to_string())
    });

    match cell {
        Ok(instance) => Ok(instance),
        Err(message) => Err(AppError::Pdfium(message.clone())),
    }
}
