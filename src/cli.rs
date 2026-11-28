// 命令行接口：用 clap 4 derive 定义转换参数与 mcp 子命令。
use std::path::PathBuf;

use clap::{ArgAction, Parser, Subcommand};

use crate::config::{ConvertOptions, Mode, OutputFormat};
use crate::error::{AppError, Result};

/// 命令行入口：不带子命令时按转换执行。
#[derive(Debug, Parser)]
#[command(
    name = "pdf-img-dump",
    version,
    about = "把 PDF 按指定处理模式导出为图片：rasterize 整页栅格化，extract 提取内嵌图片",
    long_about = "把 PDF 按指定处理模式导出为图片。\n\
                  rasterize 按 300/72 缩放渲染每页为 RGB 图片，可输出 png、jpg 或 webp；\n\
                  extract 提取页面内嵌的原始图片对象，保留原始编码并补写 300dpi 元数据。",
    after_help = "示例：\n\
                  pdf-img-dump -i case/2026-11-12_Statement.pdf\n\
                  pdf-img-dump -i case -r -m extract -o output\n\
                  pdf-img-dump mcp",
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true
)]
pub struct Cli {
    /// 转换参数；与 mcp 子命令互斥。
    #[command(flatten)]
    pub convert: ConvertArgs,

    /// 子命令；缺省时按转换执行。
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// 可用子命令。
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// 启动 MCP stdio 服务，暴露 convert_pdf 工具。
    Mcp,
}

/// 转换参数，与 MCP 工具参数一一对应。
#[derive(Debug, Clone, PartialEq, Eq, clap::Args)]
pub struct ConvertArgs {
    /// 输入 PDF 文件或目录（必填）
    #[arg(short = 'i', long = "input", value_name = "PATH", required = true)]
    pub input: Option<PathBuf>,

    /// 目录输入时的文件匹配规则
    #[arg(long = "pattern", value_name = "GLOB", default_value = "*.pdf")]
    pub pattern: String,

    /// 递归遍历子目录
    #[arg(short = 'r', long = "recursive", action = ArgAction::SetTrue)]
    pub recursive: bool,

    /// PDF 打开密码，作用于全部文件
    #[arg(short = 'p', long = "password", value_name = "PASSWORD")]
    pub password: Option<String>,

    /// 处理模式：rasterize=整页栅格化成图片，extract=提取页面内嵌图片
    #[arg(
        short = 'm',
        long = "mode",
        value_name = "MODE",
        default_value = "rasterize",
        value_parser = parse_mode_value
    )]
    pub mode: String,

    /// 输出格式：jpg、png、webp，仅 rasterize 模式有效
    #[arg(
        short = 'f',
        long = "format",
        value_name = "FORMAT",
        default_value = "png",
        value_parser = parse_format_value
    )]
    pub format: String,

    /// JPEG 质量，取值 1 到 100，仅 jpg 有效
    #[arg(
        short = 'q',
        long = "quality",
        value_name = "1-100",
        default_value_t = 90,
        value_parser = clap::value_parser!(u8).range(1..=100)
    )]
    pub quality: u8,

    /// 渲染分辨率：0 表示保留 PDF 原生比例（1 点 = 1 像素，等价 72dpi）；仅 rasterize 模式有效
    #[arg(
        short = 'd',
        long = "dpi",
        value_name = "DPI",
        default_value_t = DEFAULT_DPI,
        value_parser = clap::value_parser!(u32).range(0..=2400)
    )]
    pub dpi: u32,

    /// 输出目录
    #[arg(short = 'o', long = "output", value_name = "DIR", default_value = "output")]
    pub output: PathBuf,

    /// 目标文件已存在则跳过，不覆盖
    #[arg(long = "no-overwrite", action = ArgAction::SetTrue)]
    pub no_overwrite: bool,

    /// 并发数，0 表示按逻辑核数自动决定
    #[arg(short = 'j', long = "jobs", value_name = "N", default_value_t = 0)]
    pub jobs: usize,

    /// 增加输出详细程度，可重复：-v 输出调试，-vv 更详细
    #[arg(short = 'v', long = "verbose", action = ArgAction::Count)]
    pub verbose: u8,
}

impl ConvertArgs {
    /// 把命令行参数转换为引擎参数。
    pub fn to_options(&self) -> Result<ConvertOptions> {
        let input = self
            .input
            .clone()
            .ok_or_else(|| AppError::Arg(String::from("缺少输入路径，请用 -i/--input 指定文件或目录")))?;
        Ok(ConvertOptions {
            input,
            pattern: self.pattern.clone(),
            recursive: self.recursive,
            password: self.password.clone(),
            mode: Mode::parse(&self.mode)?,
            format: OutputFormat::parse(&self.format)?,
            quality: self.quality,
            output_dir: self.output.clone(),
            overwrite: !self.no_overwrite,
            jobs: resolve_jobs(self.jobs),
            dpi: self.dpi,
        })
    }
}

/// 把 clap 参数转换为引擎参数，供单元测试直接调用。
pub fn parse_to_options(args: &ConvertArgs) -> Result<ConvertOptions> {
    args.to_options()
}

/// 默认渲染分辨率 300dpi；0 表示保留 PDF 原生比例（等价 72dpi）。
pub const DEFAULT_DPI: u32 = 300;

/// 解析并发数：0 表示自动取逻辑核数，其余原样返回。
pub fn resolve_jobs(jobs: usize) -> usize {
    if jobs > 0 {
        return jobs;
    }
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
}

/// 校验 --mode 取值，保留原字符串以便 to_options 统一解析。
fn parse_mode_value(value: &str) -> std::result::Result<String, AppError> {
    Mode::parse(value)?;
    Ok(value.to_string())
}

/// 校验 --format 取值，保留原字符串以便 to_options 统一解析。
fn parse_format_value(value: &str) -> std::result::Result<String, AppError> {
    OutputFormat::parse(value)?;
    Ok(value.to_string())
}
