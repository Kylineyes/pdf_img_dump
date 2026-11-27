// 二进制入口：解析命令行参数，分发转换或 MCP 服务，并决定进程退出码。
use std::process::ExitCode;

use clap::Parser;
use pdf_img_dump::cli::{Cli, Command, ConvertArgs};
use pdf_img_dump::config::{ConvertOptions, ConvertReport};
use pdf_img_dump::engine;
use pdf_img_dump::mcp;
use pdf_img_dump::progress::Reporter;

fn main() -> ExitCode {
    // 解析失败时 clap 自行输出帮助或错误，并以非 0 退出。
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Mcp) => run_mcp(),
        None => run_convert(&cli.convert),
    }
}

/// 执行一次转换：全部成功退出 0，存在失败退出 1。
fn run_convert(args: &ConvertArgs) -> ExitCode {
    let reporter = Reporter::new(args.verbose);
    let opts = match args.to_options() {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("错误: {err}");
            return ExitCode::from(1);
        }
    };
    reporter.debug(&format!("参数: {opts:?}"));
    match engine::run(&opts, args.verbose) {
        Ok(report) => {
            print_summary(&reporter, &opts, &report);
            if report.has_failures() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("错误: {err:#}");
            ExitCode::from(1)
        }
    }
}

/// 输出逐文件结果与整批汇总：明细只在 verbose 下输出，失败行始终输出。
fn print_summary(reporter: &Reporter, opts: &ConvertOptions, report: &ConvertReport) {
    for item in &report.results {
        let line = format!(
            "{} -> {}：{} 张图片，跳过 {} 个",
            item.source.display(),
            item.out_dir.display(),
            item.images,
            item.skipped
        );
        if item.errors.is_empty() {
            reporter.debug(&line);
            continue;
        }
        reporter.info(&line);
        for err in &item.errors {
            reporter.error(&format!("{}: {err}", item.source.display()));
        }
    }
    let failed = report.results.iter().filter(|item| !item.errors.is_empty()).count();
    reporter.info(&format!(
        "完成：{} 个文件，{} 张图片，{} 个失败，模式 {:?}，输出目录 {}",
        report.results.len(),
        report.total_images(),
        failed,
        opts.mode,
        opts.output_dir.display()
    ));
}

/// 启动 MCP stdio 服务：构建 tokio 多线程运行时并阻塞到 stdin 关闭。
fn run_mcp() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("错误: 无法创建 tokio 运行时: {err}");
            return ExitCode::from(1);
        }
    };
    match runtime.block_on(mcp::serve()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("错误: {err:#}");
            ExitCode::from(1)
        }
    }
}
