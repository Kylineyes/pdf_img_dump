// 命令行参数解析与分级输出的集成测试。
use std::path::PathBuf;

use clap::Parser;
use clap::error::ErrorKind;
use pdf_img_dump::cli::{Cli, Command, ConvertArgs, DEFAULT_DPI, parse_to_options, resolve_jobs};
use pdf_img_dump::config::{Mode, OutputFormat};
use pdf_img_dump::progress::{Channel, Kind, Reporter};

/// 解析入口：成功返回 Cli，失败返回 clap 错误。
fn parse(argv: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(argv)
}

/// 构造一份只指定输入路径的参数，用于直接调用 to_options。
fn args_with(input: Option<&str>) -> ConvertArgs {
    ConvertArgs {
        input: input.map(PathBuf::from),
        pattern: String::from("*.pdf"),
        recursive: false,
        password: None,
        mode: String::from("rasterize"),
        format: String::from("png"),
        quality: 90,
        dpi: DEFAULT_DPI,
        output: PathBuf::from("output"),
        no_overwrite: false,
        jobs: 0,
        verbose: 0,
    }
}

/// 默认值应与规格一致：pattern、模式、格式、质量、输出目录与开关。
#[test]
fn defaults_match_spec() {
    let cli = parse(&["pdf-img-dump", "-i", "case/a.pdf"]).expect("解析应成功");
    assert!(cli.command.is_none());
    let a = &cli.convert;
    assert_eq!(a.input.as_deref(), Some(std::path::Path::new("case/a.pdf")));
    assert_eq!(a.pattern, "*.pdf");
    assert!(!a.recursive);
    assert_eq!(a.password, None);
    assert_eq!(a.mode, "rasterize");
    assert_eq!(a.format, "png");
    assert_eq!(a.quality, 90);
    assert_eq!(a.dpi, DEFAULT_DPI);
    assert_eq!(a.output, PathBuf::from("output"));
    assert!(!a.no_overwrite);
    assert_eq!(a.jobs, 0);
    assert_eq!(a.verbose, 0);
}

/// 长参数与短参数必须解析出相同结果。
#[test]
fn long_and_short_flags_equivalent() {
    let long = parse(&[
        "pdf-img-dump",
        "--input",
        "case",
        "--recursive",
        "--password",
        "pw",
        "--mode",
        "extract",
        "--format",
        "jpg",
        "--quality",
        "55",
        "--dpi",
        "144",
        "--output",
        "out",
        "--jobs",
        "3",
        "--verbose",
    ])
    .expect("长参数应解析成功");
    let short = parse(&[
        "pdf-img-dump",
        "-i",
        "case",
        "-r",
        "-p",
        "pw",
        "-m",
        "extract",
        "-f",
        "jpg",
        "-q",
        "55",
        "-d",
        "144",
        "-o",
        "out",
        "-j",
        "3",
        "-v",
    ])
    .expect("短参数应解析成功");
    assert_eq!(long.convert, short.convert);
}

/// 参数到 ConvertOptions 的映射必须完整，含 overwrite 取反与自定义 dpi。
#[test]
fn to_options_maps_all_args() {
    let cli = parse(&[
        "pdf-img-dump",
        "-i",
        "case",
        "-r",
        "-p",
        "pw",
        "-m",
        "extract",
        "-f",
        "jpg",
        "-q",
        "55",
        "-d",
        "144",
        "-o",
        "out",
        "-j",
        "3",
        "--no-overwrite",
        "-vv",
    ])
    .expect("解析应成功");
    assert_eq!(cli.convert.verbose, 2);
    let opts = parse_to_options(&cli.convert).expect("转换应成功");
    assert_eq!(opts.input, PathBuf::from("case"));
    assert_eq!(opts.pattern, "*.pdf");
    assert!(opts.recursive);
    assert_eq!(opts.password.as_deref(), Some("pw"));
    assert_eq!(opts.mode, Mode::ExtractImages);
    assert_eq!(opts.format, OutputFormat::Jpg);
    assert_eq!(opts.quality, 55);
    assert_eq!(opts.output_dir, PathBuf::from("out"));
    assert!(!opts.overwrite);
    assert_eq!(opts.jobs, 3);
    assert_eq!(opts.dpi, 144);
}

/// dpi=0 允许出现，语义为保留 PDF 原生比例。
#[test]
fn dpi_zero_is_accepted() {
    let cli = parse(&["pdf-img-dump", "-i", "case", "-d", "0"]).expect("解析应成功");
    let opts = parse_to_options(&cli.convert).expect("转换应成功");
    assert_eq!(opts.dpi, 0);
}

/// 未显式指定 --dpi 时默认 300。
#[test]
fn dpi_defaults_to_300() {
    let cli = parse(&["pdf-img-dump", "-i", "case"]).expect("解析应成功");
    let opts = parse_to_options(&cli.convert).expect("转换应成功");
    assert_eq!(opts.dpi, DEFAULT_DPI);
}

/// 模式与格式支持 a/b 与 jpeg 别名。
#[test]
fn mode_and_format_aliases() {
    let cli = parse(&["pdf-img-dump", "-i", "a.pdf", "-m", "b", "-f", "jpeg"]).expect("解析应成功");
    let opts = cli.convert.to_options().expect("转换应成功");
    assert_eq!(opts.mode, Mode::ExtractImages);
    assert_eq!(opts.format, OutputFormat::Jpg);
}

/// jobs 为 0 时必须回退到逻辑核数，为正数时原样使用。
#[test]
fn zero_jobs_uses_parallelism() {
    assert!(resolve_jobs(0) >= 1);
    assert_eq!(resolve_jobs(7), 7);
    let opts = args_with(Some("a.pdf")).to_options().expect("转换应成功");
    assert!(opts.jobs >= 1);
}

/// 质量越界 0 与 101 都必须在解析期被拒绝，边界值 100 通过。
#[test]
fn quality_out_of_range_fails() {
    for bad in ["0", "101"] {
        let err = parse(&["pdf-img-dump", "-i", "a.pdf", "-q", bad]).expect_err("越界应失败");
        assert_eq!(err.kind(), ErrorKind::ValueValidation);
    }
    let ok = parse(&["pdf-img-dump", "-i", "a.pdf", "-q", "100"]).expect("边界值应通过");
    assert_eq!(ok.convert.quality, 100);
}

/// 未知模式与未知格式在解析期报取值校验错误。
#[test]
fn invalid_mode_and_format_fail() {
    let err = parse(&["pdf-img-dump", "-i", "a.pdf", "-m", "bogus"]).expect_err("未知模式应失败");
    assert_eq!(err.kind(), ErrorKind::ValueValidation);
    let err = parse(&["pdf-img-dump", "-i", "a.pdf", "-f", "bmp"]).expect_err("未知格式应失败");
    assert_eq!(err.kind(), ErrorKind::ValueValidation);
}

/// 缺少 -i 时 clap 报必填参数缺失；to_options 也给出中文错误。
#[test]
fn missing_input_fails() {
    let err = parse(&["pdf-img-dump"]).expect_err("缺少 -i 应失败");
    assert_eq!(err.kind(), ErrorKind::MissingRequiredArgument);
    let err = args_with(None).to_options().expect_err("无输入应失败");
    assert!(err.to_string().contains("输入"));
}

/// mcp 子命令不带转换参数即可解析，此时 input 为空。
#[test]
fn mcp_subcommand_parses() {
    let cli = parse(&["pdf-img-dump", "mcp"]).expect("mcp 子命令应解析成功");
    assert_eq!(cli.command, Some(Command::Mcp));
    assert!(cli.convert.input.is_none());
}

/// 转换参数与 mcp 子命令互斥，同时给出应失败。
#[test]
fn mcp_conflicts_with_convert_args() {
    assert!(parse(&["pdf-img-dump", "-i", "a.pdf", "mcp"]).is_err());
}

/// -v 可重复累加级别。-vvv 得到 3。
#[test]
fn verbose_counts() {
    let one = parse(&["pdf-img-dump", "-i", "a.pdf", "-v"]).expect("解析应成功");
    assert_eq!(one.convert.verbose, 1);
    let three = parse(&["pdf-img-dump", "-i", "a.pdf", "-vvv"]).expect("解析应成功");
    assert_eq!(three.convert.verbose, 3);
}

/// 帮助与版本走 clap 错误通道，帮助文案为简体中文且列出全部参数。
#[test]
fn help_and_version_available() {
    let help = parse(&["pdf-img-dump", "--help"]).expect_err("帮助应走错误通道");
    assert_eq!(help.kind(), ErrorKind::DisplayHelp);
    let text = help.to_string();
    assert!(text.contains("输入 PDF 文件或目录"));
    assert!(text.contains("--no-overwrite"));
    assert!(text.contains("--pattern"));
    assert!(text.contains("栅格化"));
    let version = parse(&["pdf-img-dump", "--version"]).expect_err("版本应走错误通道");
    assert_eq!(version.kind(), ErrorKind::DisplayVersion);
}

/// 级别 0：只输出 info 与 warn/error，debug 被抑制。
#[test]
fn reporter_level_zero() {
    let r = Reporter::new(0);
    assert_eq!(r.level, 0);
    assert_eq!(r.line(Kind::Debug, "细节"), None);
    assert_eq!(
        r.line(Kind::Info, "开始"),
        Some((Channel::Stdout, String::from("开始")))
    );
    assert_eq!(
        r.line(Kind::Warn, "可疑"),
        Some((Channel::Stderr, String::from("警告: 可疑")))
    );
    assert_eq!(
        r.line(Kind::Error, "坏了"),
        Some((Channel::Stderr, String::from("错误: 坏了")))
    );
}

/// 级别 1：debug 打开并写 stdout。
#[test]
fn reporter_level_one() {
    let r = Reporter::new(1);
    assert_eq!(
        r.line(Kind::Debug, "细节"),
        Some((Channel::Stdout, String::from("调试: 细节")))
    );
    assert_eq!(
        r.line(Kind::Info, "开始"),
        Some((Channel::Stdout, String::from("开始")))
    );
}

/// 级别 2 以上统一使用方括号标签前缀。
#[test]
fn reporter_level_two_prefixes() {
    let r = Reporter::new(2);
    assert_eq!(
        r.line(Kind::Info, "x"),
        Some((Channel::Stdout, String::from("[info] x")))
    );
    assert_eq!(
        r.line(Kind::Debug, "x"),
        Some((Channel::Stdout, String::from("[debug] x")))
    );
    assert_eq!(
        r.line(Kind::Warn, "x"),
        Some((Channel::Stderr, String::from("[warn] x")))
    );
    assert_eq!(
        r.line(Kind::Error, "x"),
        Some((Channel::Stderr, String::from("[error] x")))
    );
}

/// Reporter 需可按只读引用跨线程共享，供 rayon 并行输出使用。
#[test]
fn reporter_shareable_across_threads() {
    fn assert_shareable<T: Send + Sync + Copy>(_: &T) {}
    let r = Reporter::new(1);
    assert_shareable(&r);
}
