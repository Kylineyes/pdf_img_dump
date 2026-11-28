// 运行期配置与结果类型。
use std::path::PathBuf;

use crate::error::{AppError, Result};

/// 输出模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// rasterize：整页栅格化。
    Rasterize,
    /// extract：提取页面内嵌图片。
    ExtractImages,
}

impl Mode {
    /// 从命令行字符串解析模式。
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "rasterize" | "a" => Ok(Mode::Rasterize),
            "extract" | "b" => Ok(Mode::ExtractImages),
            other => Err(AppError::Arg(format!("未知模式: {other}, 可选 rasterize 或 extract"))),
        }
    }
}

/// 图片输出格式，仅 rasterize 模式使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Jpg,
    Png,
    Webp,
}

impl OutputFormat {
    /// 从命令行字符串解析输出格式。
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Ok(OutputFormat::Jpg),
            "png" => Ok(OutputFormat::Png),
            "webp" => Ok(OutputFormat::Webp),
            other => Err(AppError::Arg(format!("未知格式: {other}, 可选 jpg、png、webp"))),
        }
    }

    /// 返回文件扩展名。
    pub fn ext(&self) -> &str {
        match self {
            OutputFormat::Jpg => "jpg",
            OutputFormat::Png => "png",
            OutputFormat::Webp => "webp",
        }
    }
}

/// 一次转换任务的完整参数。
#[derive(Clone, Debug)]
pub struct ConvertOptions {
    pub input: PathBuf,
    pub pattern: String,
    pub recursive: bool,
    pub password: Option<String>,
    pub mode: Mode,
    pub format: OutputFormat,
    pub quality: u8,
    pub output_dir: PathBuf,
    pub overwrite: bool,
    pub jobs: usize,
    pub dpi: u32,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            input: PathBuf::from("."),
            pattern: String::from("*.pdf"),
            recursive: false,
            password: None,
            mode: Mode::Rasterize,
            format: OutputFormat::Png,
            quality: 90,
            output_dir: PathBuf::from("output"),
            overwrite: true,
            jobs: 0,
            dpi: 300,
        }
    }
}

/// 计算 rasterize 缩放系数：dpi 为 0 时按 PDF 原生比例 1:1，否则 dpi/72。
pub fn scale_factor(dpi: u32) -> f32 {
    if dpi == 0 { 1.0 } else { dpi as f32 / 72.0 }
}

/// 返回写入图片元数据的实际 dpi：0 表示保留原文件比例，按 PDF 默认的 72 处理。
pub fn metadata_dpi(dpi: u32) -> u32 {
    if dpi == 0 { 72 } else { dpi }
}

/// 单个 PDF 的处理结果。
#[derive(Clone, Debug, Default)]
pub struct FileResult {
    pub source: PathBuf,
    pub out_dir: PathBuf,
    pub images: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

/// 整批处理结果。
#[derive(Clone, Debug, Default)]
pub struct ConvertReport {
    pub results: Vec<FileResult>,
}

impl ConvertReport {
    /// 是否存在任何失败。
    pub fn has_failures(&self) -> bool {
        self.results.iter().any(|item| !item.errors.is_empty())
    }

    /// 输出图片总数。
    pub fn total_images(&self) -> usize {
        self.results.iter().map(|item| item.images).sum()
    }
}
