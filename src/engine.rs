// 唯一编排入口：解析输入、按模式分派、汇总报告。
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::config::{ConvertOptions, ConvertReport, FileResult, Mode};
use crate::extract::extract_file;
use crate::input::resolve_inputs;
use crate::naming::file_output_dir;
use crate::progress::Reporter;
use crate::render::render_file;

/// 取 PDF 文件主名，缺省时回退为 output。
fn file_stem(pdf: &Path) -> String {
    pdf.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("output"))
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

/// 把单个文件的错误折叠成一条 FileResult，保证整批继续。
fn failed(pdf: &Path, out_dir: &Path, message: String) -> FileResult {
    FileResult {
        source: pdf.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        images: 0,
        skipped: 0,
        errors: vec![message],
    }
}

/// 执行一次完整转换任务并返回汇总报告。
pub fn run(opts: &ConvertOptions, verbose: u8) -> anyhow::Result<ConvertReport> {
    let reporter = Reporter::new(verbose);
    let files = resolve_inputs(&opts.input, &opts.pattern, opts.recursive)?;
    let multiple = files.len() > 1;

    let results: Vec<FileResult> = match opts.mode {
        Mode::Rasterize => {
            let mut collected = Vec::with_capacity(files.len());
            for pdf in &files {
                let out_dir = file_output_dir(&opts.output_dir, &file_stem(pdf), multiple);
                reporter.info(&format!("处理文件: {}", pdf.display()));
                let single = render_file(pdf, opts.password.as_deref(), opts, &out_dir, &reporter)
                    .unwrap_or_else(|e| failed(pdf, &out_dir, e.to_string()));
                reporter.info(&format!(
                    "完成: {} 输出 {} 张，跳过 {} 张",
                    pdf.display(),
                    single.images,
                    single.skipped
                ));
                collected.push(single);
            }
            collected
        }
        Mode::ExtractImages => {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(resolve_threads(opts.jobs))
                .build()
                .map_err(|e| anyhow::anyhow!("线程池创建失败: {e}"))?;

            let dirs: Vec<PathBuf> = files
                .iter()
                .map(|pdf| file_output_dir(&opts.output_dir, &file_stem(pdf), multiple))
                .collect();

            pool.install(|| {
                files
                    .par_iter()
                    .zip(dirs.par_iter())
                    .map(|(pdf, out_dir)| {
                        reporter.debug(&format!("提取文件: {}", pdf.display()));
                        extract_file(pdf, opts.password.as_deref(), opts, out_dir, &reporter)
                            .unwrap_or_else(|e| failed(pdf, out_dir, e.to_string()))
                    })
                    .collect()
            })
        }
    };

    let report = ConvertReport { results };
    reporter.info(&format!(
        "总计: {} 个文件，{} 张图片",
        report.results.len(),
        report.total_images()
    ));

    Ok(report)
}
