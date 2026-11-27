// 统一错误类型与结果别名。
use std::path::PathBuf;

/// 应用级错误。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("输入路径不存在: {0}")]
    InputNotFound(PathBuf),
    #[error("未匹配到任何 PDF 文件: {0}")]
    NoMatches(PathBuf),
    #[error("PDF 打开失败: {0}")]
    PdfOpen(String),
    #[error("PDF 密码错误或缺失: {0}")]
    PdfPassword(String),
    #[error("图片编码失败: {0}")]
    Encode(String),
    #[error("pdfium 初始化失败: {0}")]
    Pdfium(String),
    #[error("参数错误: {0}")]
    Arg(String),
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
}

/// 统一结果别名。
pub type Result<T> = std::result::Result<T, AppError>;
