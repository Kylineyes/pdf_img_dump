# pdf_img_dump

把 PDF 按指定处理模式导出为图片的命令行工具，同时提供 MCP 服务。

## 环境要求
- Rust 1.85 或更高（开发使用 1.97）。
- 构建阶段会自动下载预编译 pdfium 到 vendor/pdfium；下载失败只告警，可用环境变量 PDFIUM_DYNAMIC_LIB_PATH 手动指定动态库。

## 处理模式
- rasterize（整页栅格化）：把每页渲染成图片，可选 jpg、png、webp，默认 300dpi 彩色 RGB；`--dpi 0` 保留 PDF 原生比例（等价 72dpi），也可指定任意 dpi。
- extract（提取内嵌图片）：把页面里的内嵌图片按页序导出，保留原格式、不重采样，只补写 300dpi 元数据。

## 构建指令
```bash
cargo build --release
```

或使用带检查与清理的脚本：
```bash
scripts/build.ps1    # Windows
bash scripts/build.sh # Linux
```

脚本会依次执行格式检查、clippy、测试、构建，把二进制复制到 dist，最后 cargo clean 清理中间产物。

## 版本
`pdf-img-dump --version` 输出程序版本，与发布 tag 对齐（例如 tag v0.2.1 对应 0.2.1）。

## 发布产物
推送形如 v0.2.1 的 tag 会触发 GitHub Actions，构建并把三个包上传到该 tag 的 Release 页：
- pdf-img-dump-linux-amd64.tar.gz
- pdf-img-dump-linux-arm64.tar.gz
- pdf-img-dump-windows-amd64.zip

每个包内含对应平台的可执行文件与 pdfium 动态库，解压即可运行。

## 基本用法
```bash
# 单个文件，整页栅格化为 png
pdf-img-dump -i case/a.pdf -o output

# 目录批量，递归匹配，输出 webp，密码保护
pdf-img-dump -i case -r --password secret -m rasterize -f webp -o output

# 提取页面内嵌图片
pdf-img-dump -i case/a.pdf -m extract -o output

# 查看全部参数
pdf-img-dump --help
```

## 参数
| 参数 | 说明 |
| --- | --- |
| -i, --input | 必填，PDF 文件或目录 |
| --pattern | 目录匹配规则，默认 *.pdf |
| -r, --recursive | 递归子目录 |
| -p, --password | 作用于全部文件的密码 |
| -m, --mode | 处理模式：rasterize=整页栅格化成图片，extract=提取页面内嵌图片，默认 rasterize |
| -f, --format | jpg、png、webp，默认 png，仅 rasterize 模式有效 |
| -q, --quality | 1 到 100，默认 90，仅 jpg |
| -d, --dpi | 渲染分辨率，默认 300；0 表示保留 PDF 原生比例（等价 72dpi），仅 rasterize 模式有效 |
| -o, --output | 输出目录，默认 output |
| --no-overwrite | 目标存在则跳过 |
| -j, --jobs | 并发数，默认逻辑核数 |
| -v, --verbose | 可重复：每多一个 -v 提高一级（-v 输出调试，-vv 更详细） |

## 输出规则
- 命名 {序号}.{ext}，序号从 1 开始，按该文件输出总数的位数补零（如 01.png、001.jpg）。
- 单文件直接写入输出目录；多文件写入 输出目录/{stem}/。
- rasterize 默认 300dpi，`--dpi 0` 时按原生比例输出、元数据记 72dpi；extract 原样保留像素与编码，元数据固定 300dpi。
- 单文件失败会跳过并继续，末尾汇总，任一失败退出码为 1。

## MCP
```bash
pdf-img-dump mcp
```
以 stdio 传输提供 convert_pdf 工具，参数与命令行一致。客户端配置示例与 skill 说明见 skills/pdf-img-dump/SKILL.md。

## 开发约定
见 agents.md。

