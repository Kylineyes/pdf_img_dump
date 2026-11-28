//! MCP stdio 服务：注册 convert_pdf 工具，把参数转换为 ConvertOptions 后调用 engine::run。
//!
//! 工具参数与 CLI 一一对应，返回每个文件的转换摘要（图片数、跳过数与错误），
//! 以及整批的 succeeded 与 failed 统计。

use std::path::PathBuf;

use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
    transport::stdio,
};
use serde::Deserialize;

use crate::config::{ConvertOptions, ConvertReport, Mode, OutputFormat};
use crate::engine;

/// convert_pdf 工具的入参，字段与 CLI 参数一一对应。
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConvertPdfParams {
    /// 输入文件或目录路径（必填）。
    pub input: String,
    /// 目录匹配模式，默认 *.pdf。
    #[serde(default = "default_pattern")]
    pub pattern: String,
    /// 是否递归遍历子目录。
    #[serde(default)]
    pub recursive: bool,
    /// PDF 打开密码，作用于全部文件。
    #[serde(default)]
    pub password: Option<String>,
    /// 转换模式：rasterize（整页栅格化）或 extract（提取内嵌图片）。
    #[serde(default = "default_mode")]
    pub mode: String,
    /// 图片格式，仅 rasterize 有效：jpg、png、webp。
    #[serde(default = "default_format")]
    pub format: String,
    /// JPEG 质量 1 到 100，仅 jpg 有效。
    #[serde(default = "default_quality")]
    pub quality: u8,
    /// 输出目录，默认 output。
    #[serde(default = "default_output")]
    pub output: String,
    /// 输出文件已存在时是否覆盖，默认 true。
    #[serde(default = "default_overwrite")]
    pub overwrite: bool,
    /// 并发线程数，0 表示按逻辑核数。
    #[serde(default)]
    pub jobs: usize,
    /// 渲染分辨率，仅 rasterize 有效；72 表示与 PDF 页面尺寸 1:1。
    #[serde(default = "default_dpi")]
    pub dpi: u32,
}

/// pattern 默认值。
fn default_pattern() -> String {
    String::from("*.pdf")
}

/// mode 默认值。
fn default_mode() -> String {
    String::from("rasterize")
}

/// format 默认值。
fn default_format() -> String {
    String::from("png")
}

/// quality 默认值。
fn default_quality() -> u8 {
    90
}

/// output 默认值。
fn default_output() -> String {
    String::from("output")
}

/// dpi 默认值。
fn default_dpi() -> u32 {
    300
}

/// overwrite 默认值。
fn default_overwrite() -> bool {
    true
}

/// MCP 服务实现，持有工具路由表。
#[derive(Debug, Clone)]
pub struct PdfImgDumpServer {
    tool_router: ToolRouter<Self>,
}

impl PdfImgDumpServer {
    /// 构建服务并初始化工具路由。
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }
}

impl Default for PdfImgDumpServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router(router = tool_router)]
impl PdfImgDumpServer {
    /// 把 PDF 按指定处理模式导出为图片。
    #[tool(
        name = "convert_pdf",
        description = "把单个 PDF 或目录中匹配的 PDF 按指定处理模式导出为图片；\
rasterize 模式整页栅格化为 jpg/png/webp（固定 300dpi），extract 模式按页序提取页面内嵌图片并保留原始编码。\
返回每个文件的图片数、跳过数与错误，以及整批的 succeeded 与 failed。"
    )]
    async fn convert_pdf(&self, params: Parameters<ConvertPdfParams>) -> Result<String, String> {
        let p = params.0;
        if !(1..=100).contains(&p.quality) {
            return Err(format!("quality 必须在 1 到 100 之间，当前为 {}", p.quality));
        }
        if !(1..=2400).contains(&p.dpi) {
            return Err(format!("dpi 必须在 1 到 2400 之间，当前为 {}", p.dpi));
        }
        let mode = Mode::parse(&p.mode).map_err(|err| err.to_string())?;
        let format = OutputFormat::parse(&p.format).map_err(|err| err.to_string())?;
        let opts = ConvertOptions {
            input: PathBuf::from(&p.input),
            pattern: p.pattern,
            recursive: p.recursive,
            password: p.password,
            mode,
            format,
            quality: p.quality,
            output_dir: PathBuf::from(&p.output),
            overwrite: p.overwrite,
            jobs: p.jobs,
            dpi: p.dpi,
        };
        // engine::run 为同步阻塞实现，放到阻塞线程池执行以免占用异步运行时线程。
        let report = tokio::task::spawn_blocking(move || engine::run(&opts, 0))
            .await
            .map_err(|err| format!("转换任务执行失败: {err}"))?
            .map_err(|err| err.to_string())?;
        build_summary(&report).map_err(|err| err.to_string())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PdfImgDumpServer {}

/// 启动 MCP stdio 服务，阻塞直到 stdin 关闭。
pub async fn serve() -> anyhow::Result<()> {
    let service = PdfImgDumpServer::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

/// 把整批转换结果序列化为 JSON 摘要字符串。
fn build_summary(report: &ConvertReport) -> Result<String, serde_json::Error> {
    let files = report
        .results
        .iter()
        .map(|item| {
            serde_json::json!({
                "source": item.source.display().to_string(),
                "out_dir": item.out_dir.display().to_string(),
                "images": item.images,
                "skipped": item.skipped,
                "errors": item.errors,
            })
        })
        .collect::<Vec<_>>();
    let failed = report.results.iter().filter(|item| !item.errors.is_empty()).count();
    let succeeded = report.results.len().saturating_sub(failed);
    serde_json::to_string(&serde_json::json!({
        "succeeded": succeeded,
        "failed": failed,
        "files": files,
    }))
}
