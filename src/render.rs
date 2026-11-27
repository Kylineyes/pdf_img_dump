// 模式 A：把 PDF 每页按目标 dpi 栅格化为图片，页级并行。
use std::path::Path;

use pdfium_render::prelude::PdfRenderConfig;
use rayon::prelude::*;

use crate::config::{ConvertOptions, FileResult, OutputFormat};
use crate::error::{AppError, Result};
use crate::meta::{write_dpi_jpeg, write_dpi_png};
use crate::naming::{image_filename, pad_width};
use crate::output::{encode_image, flatten_white};
use crate::pdfium_ctx::pdfium;
use crate::progress::Reporter;

/// 单页处理结果。
enum PageOutcome {
    Written,
    Skipped,
}

/// 计算实际使用的线程数，opts.jobs 为 0 时取逻辑核数。
fn resolve_threads(jobs: usize) -> usize {
    if jobs == 0 {
        std::thread::available_parallelism()
            .map(|value| value.get())
            .unwrap_or(1)
    } else {
        jobs
    }
}

/// 处理模式 A 下的单个 PDF 文件，返回该文件的处理结果。
pub fn render_file(
    pdf: &Path,
    password: Option<&str>,
    opts: &ConvertOptions,
    out_dir: &Path,
    reporter: &Reporter,
) -> Result<FileResult> {
    let instance = pdfium()?;
    let document = instance
        .load_pdf_from_file(pdf, password)
        .map_err(|e| AppError::PdfOpen(e.to_string()))?;

    let page_count = document.pages().len() as usize;
    let stem = pdf
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("output"));

    let mut result = FileResult {
        source: pdf.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        ..FileResult::default()
    };

    if page_count == 0 {
        reporter.warn(&format!("{} 没有可渲染的页面", pdf.display()));
        return Ok(result);
    }

    std::fs::create_dir_all(out_dir)?;
    let width = pad_width(page_count);
    let scale = opts.dpi as f32 / 72.0;
    let ext = opts.format.ext();

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(resolve_threads(opts.jobs))
        .build()
        .map_err(|e| AppError::Arg(format!("线程池创建失败: {e}")))?;

    let outcomes: Vec<std::result::Result<PageOutcome, String>> = pool.install(|| {
        (0..page_count)
            .into_par_iter()
            .map(|index| -> std::result::Result<PageOutcome, String> {
                let page_number = index + 1;
                let page = document
                    .pages()
                    .get(index as i32)
                    .map_err(|e| format!("第 {page_number} 页打开失败: {e}"))?;
                let config = PdfRenderConfig::new().scale_page_by_factor(scale);
                let bitmap = page
                    .render_with_config(&config)
                    .map_err(|e| format!("第 {page_number} 页渲染失败: {e}"))?;
                let image = bitmap
                    .as_image()
                    .map_err(|e| format!("第 {page_number} 页位图转换失败: {e}"))?;
                let rgb = flatten_white(&image);

                let file_name = image_filename(&stem, page_number, width, ext);
                let target = out_dir.join(&file_name);
                if !opts.overwrite && target.exists() {
                    return Ok(PageOutcome::Skipped);
                }

                encode_image(&rgb, opts.format, opts.quality, &target).map_err(|e| e.to_string())?;
                match opts.format {
                    OutputFormat::Png => write_dpi_png(&target, opts.dpi).map_err(|e| e.to_string())?,
                    OutputFormat::Jpg => write_dpi_jpeg(&target, opts.dpi).map_err(|e| e.to_string())?,
                    OutputFormat::Webp => {}
                }
                Ok(PageOutcome::Written)
            })
            .collect()
    });

    for (index, outcome) in outcomes.into_iter().enumerate() {
        match outcome {
            Ok(PageOutcome::Written) => {
                result.images += 1;
                reporter.debug(&format!("{} 第 {} 页已输出", pdf.display(), index + 1));
            }
            Ok(PageOutcome::Skipped) => {
                result.skipped += 1;
                reporter.debug(&format!("{} 第 {} 页已存在，跳过", pdf.display(), index + 1));
            }
            Err(message) => result.errors.push(message),
        }
    }

    Ok(result)
}
