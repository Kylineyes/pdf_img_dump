//! 模式 B：从 PDF 每页按页序与对象序提取内嵌图片并导出。
//!
//! 导出优先保留原始编码：DCTDecode 存 jpg、JPXDecode 存 jp2、PNG 兼容存 png；
//! 原始编码不可用时解码为位图，平铺白底后重编码为 PNG 并输出告警。

use std::fs;
use std::path::{Path, PathBuf};

use pdfium_render::prelude::{
    PdfDocument, PdfPageImageObject, PdfPageObjectType, PdfPageObjectsCommon, PdfiumError, PdfiumInternalError,
};

use crate::config::{ConvertOptions, FileResult, OutputFormat};
use crate::error::{AppError, Result};
use crate::meta::{write_dpi_jpeg, write_dpi_png};
use crate::naming::{image_filename, pad_width};
use crate::output::{encode_image, flatten_white};
use crate::pdfium_ctx::pdfium;
use crate::progress::Reporter;

/// 内嵌图片可以原样保留的编码格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawImageFormat {
    /// DCTDecode（JPEG）编码。
    Jpeg,
    /// JPXDecode（JPEG 2000）编码。
    Jpeg2000,
    /// PNG 编码。
    Png,
}

impl RawImageFormat {
    /// 该编码对应的输出文件扩展名。
    pub fn ext(self) -> &'static str {
        match self {
            RawImageFormat::Jpeg => "jpg",
            RawImageFormat::Jpeg2000 => "jp2",
            RawImageFormat::Png => "png",
        }
    }
}

/// 单个图片对象的导出结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExportOutcome {
    /// 已写出文件。
    Written,
    /// 目标文件已存在且禁止覆盖。
    Skipped,
}

/// 按 `/Filter` 链与字节签名判定原始编码能否直接落盘。
///
/// 只有滤镜链为单一 DCTDecode 或 JPXDecode 且字节签名吻合，或字节签名明确为 PNG 时
/// 才返回对应格式；FlateDecode、CCITTFaxDecode、JBIG2Decode 与空数据等一律返回 None，
/// 由调用方走解码重编码分支。
pub fn classify_raw_image(raw: &[u8], filters: &[String]) -> Option<RawImageFormat> {
    if raw.is_empty() {
        return None;
    }

    let from_filter = match filters {
        [single] if single.eq_ignore_ascii_case("dctdecode") => Some(RawImageFormat::Jpeg),
        [single] if single.eq_ignore_ascii_case("jpxdecode") => Some(RawImageFormat::Jpeg2000),
        [] => None,
        // 多滤镜链（如 FlateDecode 叠加 DCTDecode）无法保证原始流是独立图片文件，交给解码分支。
        _ => return None,
    };

    match from_filter {
        // 滤镜声明与字节签名必须一致，避免把异常流写成错误的扩展名。
        Some(format) => {
            if signature_detect(raw) == Some(format) {
                Some(format)
            } else {
                None
            }
        }
        // 滤镜信息缺失时按字节签名兜底识别。
        None => signature_detect(raw),
    }
}

/// 按字节签名识别可原样落盘的图片格式。
fn signature_detect(raw: &[u8]) -> Option<RawImageFormat> {
    const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];
    const JP2_SIGNATURE: &[u8] = &[0x00, 0x00, 0x00, 0x0C, 0x6A, 0x50, 0x20, 0x20];
    const J2K_SIGNATURE: &[u8] = &[0xFF, 0x4F, 0xFF, 0x51];

    if raw.starts_with(PNG_SIGNATURE) {
        Some(RawImageFormat::Png)
    } else if raw.starts_with(JPEG_SIGNATURE) {
        Some(RawImageFormat::Jpeg)
    } else if raw.starts_with(JP2_SIGNATURE) || raw.starts_with(J2K_SIGNATURE) {
        Some(RawImageFormat::Jpeg2000)
    } else {
        None
    }
}

/// 单次调用的导出上下文，避免导出函数参数过长。
struct ExportScope<'a, 'doc> {
    /// 当前文档，解码重编码时需要传给 pdfium。
    document: &'a PdfDocument<'doc>,
    /// 当前文件的目标目录。
    out_dir: &'a Path,
    /// 当前文件去掉扩展名后的名字。
    stem: &'a str,
    /// 序号补零宽度。
    width: usize,
    /// 当前图片在整个文件中的序号，从 1 开始。
    index: usize,
    /// 当前页的页码，从 1 开始，仅用于提示。
    page_number: usize,
    /// 当前对象在页内的序号，从 1 开始，仅用于提示。
    object_number: usize,
    /// 本次转换参数。
    opts: &'a ConvertOptions,
    /// 分级输出器。
    reporter: &'a Reporter,
}

impl ExportScope<'_, '_> {
    /// 按序号与格式拼出目标文件路径。
    fn target_path(&self, ext: &str) -> PathBuf {
        self.out_dir
            .join(image_filename(self.stem, self.index, self.width, ext))
    }
}

/// 处理模式 B：提取单个 PDF 的内嵌图片。
///
/// 第一遍统计全部图片对象数量以确定序号补零宽度，第二遍按页序与对象序导出。
/// 文件内严格顺序执行；单个对象失败只记入 `errors` 并继续处理后续对象。
pub fn extract_file(
    pdf: &Path,
    password: Option<&str>,
    opts: &ConvertOptions,
    out_dir: &Path,
    reporter: &Reporter,
) -> Result<FileResult> {
    if !pdf.exists() {
        return Err(AppError::InputNotFound(pdf.to_path_buf()));
    }

    let instance = pdfium()?;

    let document = instance
        .load_pdf_from_file(pdf, password)
        .map_err(|err| map_open_error(pdf, err))?;

    let mut result = FileResult {
        source: pdf.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        ..FileResult::default()
    };

    let total = count_image_objects(&document);
    let width = pad_width(total);

    reporter.info(&format!("{}: 内嵌图片对象 {} 个", pdf.display(), total));

    if total > 0 {
        fs::create_dir_all(out_dir)?;
    }

    let stem = pdf
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("page"));

    let pages = document.pages();
    let mut index = 0usize;

    // pdfium 的页码索引为 c_int，这里统一换算成从 1 开始的无符号页码用于提示。
    for page_index in 0..pages.len() {
        let page = match pages.get(page_index) {
            Ok(page) => page,
            Err(err) => {
                result.errors.push(format!("第 {} 页读取失败: {err}", page_index + 1));
                continue;
            }
        };

        let objects = page.objects();

        for object_index in 0..objects.len() {
            let object = match objects.get(object_index) {
                Ok(object) => object,
                Err(err) => {
                    result.errors.push(format!(
                        "第 {} 页第 {} 个对象读取失败: {err}",
                        page_index + 1,
                        object_index + 1
                    ));
                    continue;
                }
            };

            // 非图片对象直接跳过，不占用序号。
            let Some(image) = object.as_image_object() else {
                continue;
            };

            index += 1;

            let scope = ExportScope {
                document: &document,
                out_dir,
                stem: &stem,
                width,
                index,
                page_number: usize::try_from(page_index).map_or(1, |value| value + 1),
                object_number: object_index + 1,
                opts,
                reporter,
            };

            match export_image_object(image, &scope) {
                Ok(ExportOutcome::Written) => result.images += 1,
                Ok(ExportOutcome::Skipped) => result.skipped += 1,
                Err(err) => result
                    .errors
                    .push(format!("第 {} 页第 {} 个图片: {err}", page_index + 1, index)),
            }
        }
    }

    reporter.info(&format!(
        "{}: 导出 {} 张，跳过 {} 个，失败 {} 个",
        pdf.display(),
        result.images,
        result.skipped,
        result.errors.len()
    ));

    Ok(result)
}

/// 统计文档内全部图片对象数量，顺序与导出顺序一致。
///
/// 统计阶段不记录错误，无法读取的页与对象会在导出阶段上报。
fn count_image_objects(document: &PdfDocument<'_>) -> usize {
    let pages = document.pages();
    let mut count = 0usize;

    for page_index in 0..pages.len() {
        let Ok(page) = pages.get(page_index) else {
            continue;
        };

        let objects = page.objects();

        for object_index in 0..objects.len() {
            if let Ok(object) = objects.get(object_index)
                && object.object_type() == PdfPageObjectType::Image
            {
                count += 1;
            }
        }
    }

    count
}

/// 导出单个图片对象。
fn export_image_object(
    image: &PdfPageImageObject<'_>,
    scope: &ExportScope<'_, '_>,
) -> std::result::Result<ExportOutcome, String> {
    let filters = image.filters();

    let names: Vec<String> = filters
        .as_range()
        .filter_map(|index| filters.get(index).ok().map(|filter| filter.name().to_owned()))
        .collect();

    let raw = image.get_raw_image_data().unwrap_or_else(|err| {
        scope
            .reporter
            .debug(&format!("原始编码读取失败，改用解码重编码: {err}"));
        Vec::new()
    });

    if let Some(format) = classify_raw_image(&raw, &names) {
        let path = scope.target_path(format.ext());

        if !scope.opts.overwrite && path.exists() {
            return Ok(ExportOutcome::Skipped);
        }

        write_raw_image(&path, &raw, format, scope.opts.dpi).map_err(|err| err.to_string())?;

        scope
            .reporter
            .debug(&format!("保留原始编码 {}: {}", format.ext(), path.display()));

        return Ok(ExportOutcome::Written);
    }

    let path = scope.target_path(OutputFormat::Png.ext());

    if !scope.opts.overwrite && path.exists() {
        return Ok(ExportOutcome::Skipped);
    }

    scope.reporter.warn(&format!(
        "第 {} 页第 {} 个对象无可用原始编码，已解码重编码为 PNG: {}",
        scope.page_number,
        scope.object_number,
        path.display()
    ));

    decode_to_png(image, scope.document, &path, scope.opts).map_err(|err| err.to_string())?;

    Ok(ExportOutcome::Written)
}

/// 原始编码直接落盘，并按格式写入 300dpi 元数据，不做重采样。
fn write_raw_image(path: &Path, raw: &[u8], format: RawImageFormat, dpi: u32) -> Result<()> {
    fs::write(path, raw)?;

    match format {
        RawImageFormat::Jpeg => write_dpi_jpeg(path, dpi),
        RawImageFormat::Png => write_dpi_png(path, dpi),
        // JPEG 2000 没有通用的元数据写入器，保持原始字节不变。
        RawImageFormat::Jpeg2000 => Ok(()),
    }
}

/// 原始编码不可用时解码为位图，平铺白底后重编码为 PNG，并写入 dpi 元数据。
fn decode_to_png(
    image: &PdfPageImageObject<'_>,
    document: &PdfDocument<'_>,
    path: &Path,
    opts: &ConvertOptions,
) -> Result<()> {
    let decoded = image
        .get_processed_image(document)
        // 处理后的位图不可得时退回对象自带的原始位图。
        .or_else(|_| image.get_raw_image())
        .map_err(|err| AppError::Encode(format!("内嵌图片解码失败: {err}")))?;

    let rgb = flatten_white(&decoded);

    encode_image(&rgb, OutputFormat::Png, opts.quality, path)?;

    write_dpi_png(path, opts.dpi)
}

/// 把 pdfium 打开错误映射为应用错误，密码错误单独区分。
fn map_open_error(path: &Path, err: PdfiumError) -> AppError {
    let detail = format!("{}: {err}", path.display());

    match err {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => AppError::PdfPassword(detail),
        _ => AppError::PdfOpen(detail),
    }
}
