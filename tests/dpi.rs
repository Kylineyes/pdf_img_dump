// dpi 换算单元测试：0 表示保留 PDF 原生比例。
use pdf_img_dump::config::{metadata_dpi, scale_factor};

#[test]
fn zero_dpi_means_native_scale() {
    assert_eq!(scale_factor(0), 1.0);
    assert_eq!(metadata_dpi(0), 72);
}

#[test]
fn normal_dpi_divides_by_72() {
    assert_eq!(scale_factor(72), 1.0);
    assert!((scale_factor(300) - 300.0 / 72.0).abs() < f32::EPSILON);
    assert_eq!(metadata_dpi(300), 300);
    assert_eq!(metadata_dpi(600), 600);
}
