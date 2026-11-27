// 构建脚本：准备 pdfium 动态库，任何失败只告警不影响编译。
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// pdfium 动态库在各平台下的候选文件名。
const LIB_NAMES: [&str; 3] = ["pdfium.dll", "libpdfium.so", "libpdfium.dylib"];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PDFIMGDUMP_SKIP_PDFIUM");
    println!("cargo:rerun-if-env-changed=PDFIMGDUMP_PDFIUM_URL");

    if let Err(message) = ensure_pdfium() {
        println!("cargo:warning=pdfium 准备失败: {message}（仅告警，编译继续）");
    }
}

/// 在给定目录的 bin 与 lib 子目录中查找动态库。
fn find_library(dir: &Path) -> Option<PathBuf> {
    for sub in ["bin", "lib"] {
        for name in LIB_NAMES {
            let candidate = dir.join(sub).join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// 确保对应目标平台目录下存在动态库，必要时下载并解压。
///
/// 按目标三元组分目录存放，避免同一工作区里多个目标架构互相覆盖。
fn ensure_pdfium() -> Result<(), String> {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?;
    let vendor = PathBuf::from(&manifest_dir).join("vendor").join("pdfium");
    let target_triple = env::var("TARGET").unwrap_or_default();
    let platform_dir = if target_triple.is_empty() {
        vendor.clone()
    } else {
        vendor.join(&target_triple)
    };

    if find_library(&platform_dir).is_some() || find_library(&vendor).is_some() {
        return Ok(());
    }

    if env::var_os("PDFIMGDUMP_SKIP_PDFIUM").is_some() {
        println!(
            "cargo:warning=已设置 PDFIMGDUMP_SKIP_PDFIUM，跳过下载，请手动放置动态库到 vendor/pdfium/{target_triple}"
        );
        return Ok(());
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let asset = match (target_os.as_str(), target_arch.as_str()) {
        ("windows", "x86_64") => "pdfium-win-x64.tgz",
        ("windows", "aarch64") => "pdfium-win-arm64.tgz",
        ("linux", "x86_64") => "pdfium-linux-x64.tgz",
        ("linux", "aarch64") => "pdfium-linux-arm64.tgz",
        ("macos", "x86_64") => "pdfium-mac-x64.tgz",
        ("macos", "aarch64") => "pdfium-mac-arm64.tgz",
        (os, arch) => return Err(format!("暂不支持的目标平台: {os}/{arch}")),
    };

    let url = env::var("PDFIMGDUMP_PDFIUM_URL")
        .unwrap_or_else(|_| format!("https://github.com/bblanchon/pdfium-binaries/releases/latest/download/{asset}"));

    println!("cargo:warning=开始下载 pdfium: {url}");
    let response = ureq::get(&url).call().map_err(|e| format!("HTTP 请求失败: {e}"))?;
    let mut payload: Vec<u8> = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut payload)
        .map_err(|e| format!("读取响应失败: {e}"))?;

    fs::create_dir_all(&platform_dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let decoder = flate2::read::GzDecoder::new(std::io::Cursor::new(payload));
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(&platform_dir).map_err(|e| format!("解压失败: {e}"))?;

    match find_library(&platform_dir) {
        Some(path) => {
            println!("cargo:warning=pdfium 已就绪: {}", path.display());
            Ok(())
        }
        None => Err(String::from("解压完成但未找到 pdfium 动态库")),
    }
}
