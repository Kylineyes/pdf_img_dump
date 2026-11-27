// 输入解析单元测试。
use std::fs;
use std::path::Path;

use pdf_img_dump::error::AppError;
use pdf_img_dump::input::resolve_inputs;

/// 创建一个内容简单的 PDF 占位文件。
fn touch_pdf(path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, b"%PDF-1.4\n%%EOF\n").unwrap();
}

#[test]
fn file_input_accepts_pdf_ignoring_case() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.PDF");
    touch_pdf(&file);

    let result = resolve_inputs(&file, "*.pdf", false).unwrap();
    assert_eq!(result, vec![file]);
}

#[test]
fn file_input_rejects_non_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("note.txt");
    fs::write(&file, b"hello").unwrap();

    let result = resolve_inputs(&file, "*.pdf", false);
    assert!(matches!(result, Err(AppError::Arg(_))));
}

#[test]
fn missing_input_reports_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nothing.pdf");

    let result = resolve_inputs(&missing, "*.pdf", false);
    assert!(matches!(result, Err(AppError::InputNotFound(_))));
}

#[test]
fn directory_non_recursive_matches_current_level() {
    let dir = tempfile::tempdir().unwrap();
    touch_pdf(&dir.path().join("a.pdf"));
    fs::write(dir.path().join("b.txt"), b"x").unwrap();
    touch_pdf(&dir.path().join("sub").join("c.pdf"));

    let result = resolve_inputs(dir.path(), "*.pdf", false).unwrap();
    assert_eq!(result, vec![dir.path().join("a.pdf")]);
}

#[test]
fn directory_recursive_includes_nested_and_sorts() {
    let dir = tempfile::tempdir().unwrap();
    touch_pdf(&dir.path().join("a.pdf"));
    touch_pdf(&dir.path().join("sub").join("c.pdf"));
    touch_pdf(&dir.path().join("sub").join("b.pdf"));

    let result = resolve_inputs(dir.path(), "*.pdf", true).unwrap();
    let mut expected = vec![
        dir.path().join("a.pdf"),
        dir.path().join("sub").join("b.pdf"),
        dir.path().join("sub").join("c.pdf"),
    ];
    expected.sort();
    assert_eq!(result, expected);
}

#[test]
fn directory_without_pdf_reports_no_matches() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("only.txt"), b"x").unwrap();

    let result = resolve_inputs(dir.path(), "*.pdf", false);
    assert!(matches!(result, Err(AppError::NoMatches(_))));
}
