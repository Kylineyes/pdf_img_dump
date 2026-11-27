// pdf_img_dump 库入口：统一导出各模块，供二进制与 MCP 复用。
pub mod cli;
pub mod config;
pub mod engine;
pub mod error;
pub mod extract;
pub mod input;
pub mod mcp;
pub mod meta;
pub mod naming;
pub mod output;
pub mod pdfium_ctx;
pub mod progress;
pub mod render;

pub use config::{ConvertOptions, ConvertReport, FileResult, Mode, OutputFormat};
pub use engine::run;
pub use error::{AppError, Result};
