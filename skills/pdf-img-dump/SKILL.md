---
name: pdf-img-dump
description: 把单个 PDF 或目录中匹配的 PDF 按指定处理模式（rasterize 整页栅格化或 extract 提取内嵌图片）导出为图片，提供 CLI 与 MCP 两种入口。
---

# pdf-img-dump

## 用途

pdf-img-dump 是一个 Rust 编写的 PDF 导出图片工具，按指定处理模式输出图片：
rasterize 把每页栅格化为图片，extract 提取页面里的内嵌图片；
同时提供命令行（CLI）与 Model Context Protocol（MCP）两种调用方式，便于脚本批处理与 AI 客户端直接调用。

## 安装与构建

- 依赖 Rust 1.85 及以上（edition 2024）。
- 运行期需要 pdfium 动态库。构建脚本会尝试从 bblanchon/pdfium-binaries 下载到 vendor/pdfium；
  下载失败只告警，不中断编译。库按目标三元组放在 vendor/pdfium/<target>/bin 或 lib；
  也可手动放到 vendor/pdfium/bin、vendor/pdfium/lib，或用环境变量 PDFIUM_DYNAMIC_LIB_PATH 指向该库。
- 如需离线构建、跳过自动下载，设置环境变量 PDFIMGDUMP_SKIP_PDFIUM=1。

```bash
cargo build --release
# 产物：target/release/pdf-img-dump（Windows 为 pdf-img-dump.exe）
```

## CLI 用法

```text
pdf-img-dump -i <输入> [选项]
```

| 参数 | 说明 | 默认值 |
| --- | --- | --- |
| -i, --input | 输入文件或目录，必填 | 无 |
| --pattern | 目录匹配模式 | *.pdf |
| -r, --recursive | 递归子目录 | 关闭 |
| -p, --password | PDF 打开密码，作用于全部文件 | 无 |
| -m, --mode | rasterize 或 extract | rasterize |
| -f, --format | jpg、png、webp，仅 rasterize 模式有效 | png |
| -q, --quality | JPEG 质量 1 到 100，仅 jpg 有效 | 90 |
| -d, --dpi | 渲染分辨率，仅 rasterize 有效；0 表示保留 PDF 原生比例 | 300 |
| -o, --output | 输出目录 | ./output |
| --no-overwrite | 输出已存在则跳过 | 关闭（即默认覆盖） |
| -j, --jobs | 并发线程数 | 逻辑核数 |
| -v, --verbose | 提高输出级别，可重复 | 关闭 |
| -h, --help | 输出全部命令帮助 | 无 |

```bash
# 整页栅格化为 PNG
pdf-img-dump -i case/report.pdf -o output

# 提取内嵌图片
pdf-img-dump -i case -r -m extract -o output

# 指定 JPEG 质量并限制 4 线程
pdf-img-dump -i case/report.pdf -f jpg -q 85 -j 4
```

## rasterize 与 extract 的差异

- rasterize（整页栅格化）：把每页按 dpi/72 缩放渲染为位图（默认 300dpi；-d 0 保留原生比例），统一转成 RGB，透明区域平铺白底，
  再编码为 jpg、png 或无损 webp。适合需要与原始版面完全一致的场景，可用 -f 选格式、-q 调 JPEG 质量。
- extract（提取内嵌图片）：遍历页面对象，按页序与对象序提取内嵌图片，保留原始编码，不重采样；
  只补写 300dpi 元数据。不支持的编码会跳过并告警，适合从 PDF 中回收原始素材图片。
  extract 下 -f 与 -q 不生效。

## 输出规格与补零规则

- rasterize 默认按 300dpi 渲染，-d/--dpi 可改；0 表示保留 PDF 原生比例，元数据记 72dpi。
- extract 不重采样，只给原始图片补写 300dpi 元数据，与 --dpi 无关。
- 文件命名格式为 {序号}.{ext}，序号从 1 开始。
- 序号按该文件输出图片总数的位数补零：例如共 12 张则为 01、02……12；共 3 张则为 1、2、3。
- 单文件输入直接写入输出目录；多文件输入每个 PDF 写入 输出目录/{stem}/ 子目录，避免同名冲突。

## MCP 配置

MCP 子命令以 stdio 传输启动，注册工具 convert_pdf，参数与 CLI 一一对应
（input 必填；pattern 默认 *.pdf；recursive；password；mode 取 rasterize 或 extract；
format 取 jpg/png/webp；quality 1 到 100；dpi 默认 300（0 为原生比例）；output 默认 output；overwrite 默认 true；jobs 默认 0）。
返回 JSON 摘要包含每个文件的 source、out_dir、images、skipped、errors，以及整批 succeeded 与 failed。

```json
{
  "mcpServers": {
    "pdf-img-dump": {
      "command": "pdf-img-dump",
      "args": ["mcp"]
    }
  }
}
```

若 pdf-img-dump 不在 PATH，把 command 写成二进制绝对路径，例如：
D:/project/pdf_img_dump/target/release/pdf-img-dump.exe。
