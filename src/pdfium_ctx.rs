// pdfium 动态库定位与进程内单例。
use std::path::PathBuf;
use std::sync::OnceLock;

use pdfium_render::prelude::Pdfium;

use crate::error::{AppError, Result};

/// 动态库文件名候选。
const LIB_NAMES: [&str; 3] = ["pdfium.dll", "libpdfium.so", "libpdfium.dylib"];

/// 相对目录候选；空字符串表示与可执行文件同目录。
const SUB_DIRS: [&str; 3] = ["", "vendor/pdfium/bin", "vendor/pdfium/lib"];

/// 查找 pdfium 动态库路径。
///
/// 依次检查环境变量 PDFIUM_DYNAMIC_LIB_PATH，可执行文件目录、编译期工程根、当前工作目录
/// 下的同名动态库与 vendor 子目录，便于发布包把动态库放在可执行文件旁边。
pub fn pdfium_library_path() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
        }
    }
    roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    roots.push(PathBuf::from("."));

    for root in &roots {
        for sub in SUB_DIRS {
            let base = if sub.is_empty() { root.clone() } else { root.join(sub) };
            for name in LIB_NAMES {
                let candidate = base.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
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
