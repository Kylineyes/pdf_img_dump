# pdf_img_dump 实施计划（v0.1）

## 1. 目标
提供 CLI 与 MCP 两种入口，把单个 PDF 或目录中匹配规则的 PDF 按指定处理模式导出为图片；rasterize 整页栅格化，extract 提取内嵌图片。

## 2. 技术选型
- PDF 渲染使用 pdfium-render 0.9.6，运行时动态加载 pdfium 动态库。
- mupdf 0.8 否决：许可证 AGPL-3.0 与本仓库 MIT 冲突，且 mupdf-sys 需要源码编译 C 工具链。
- 两库导出逻辑对比结论：均按缩放矩阵渲染页面得到像素缓冲再编码为图片，语义一致，故选 pdfium。
- 图片编码使用 image 0.25，提供 PNG、JPEG、无损 WebP。
- CLI 使用 clap 4 derive，并发使用 rayon，匹配使用 glob，MCP 使用 rmcp 3 与 tokio。

## 3. 目录结构
```
Cargo.toml
build.rs
rustfmt.toml
.cargo/config.toml
src/lib.rs
src/main.rs
src/config.rs
src/error.rs
src/engine.rs
src/input.rs
src/naming.rs
src/pdfium_ctx.rs
src/render.rs
src/extract.rs
src/output.rs
src/meta.rs
src/progress.rs
src/cli.rs
src/mcp.rs
tests/
skills/pdf-img-dump/SKILL.md
scripts/build.ps1
scripts/build.sh
.github/workflows/release.yml
```

## 4. 依赖与归属
Cargo.toml 由 lead 建立并包含全部依赖。仅 engine 允许微调 pdfium-render 与 image 的 feature 组合以通过编译，其余 agent 禁止修改。

## 5. 共享 API 契约
- config.rs 定义 Mode、OutputFormat、ConvertOptions、FileResult、ConvertReport。
- error.rs 定义 AppError 与 Result 别名。
- engine::run(opts, verbose) 为唯一编排入口，返回 ConvertReport。
- input::resolve_inputs(input, pattern, recursive) 返回排序后的 PDF 路径列表。
- naming::pad_width、image_filename、file_output_dir 负责编号与目录。
- pdfium_ctx::pdfium 返回进程内单例 Pdfium 引用，按 vendor 路径绑定。
- render::render_file 处理模式 A 单个文件，返回 FileResult。
- extract::extract_file 处理模式 B 单个文件，返回 FileResult。
- output::encode_image 把 RGB 图编码为指定格式。
- meta::write_dpi_png 与 write_dpi_jpeg 写入 300dpi 元数据。
- progress::Reporter 负责分级输出，级别由 verbose 控制。

## 6. CLI 规格
- -i / --input 必填，文件或目录。
- --pattern 默认 *.pdf。
- -r / --recursive 递归。
- -p / --password 可选，作用于全部文件。
- -m / --mode 取值 rasterize 或 extract，默认 rasterize。
- -f / --format 取值 jpg、png、webp，默认 png，仅 rasterize 模式有效。
- -q / --quality 1 到 100，默认 90，仅 jpg 有效。
- -d / --dpi 渲染分辨率，默认 300，0 表示保留 PDF 原生比例（等价 72dpi），仅 rasterize 有效。
- -o / --output 默认 ./output。
- --no-overwrite 已存在则跳过。
- -j / --jobs 默认逻辑核数。
- -v / --verbose 可重复，提高输出级别。
- -h / --help 输出全部命令帮助。
- mcp 子命令启动 MCP stdio 服务。

## 7. 行为细则
- 命名：{序号}.{ext}，序号从 1 开始，按该文件输出总数的位数补零（如 01.png）。
- 布局：单文件直接写入输出目录；多文件写入 输出目录/{stem}/。
- 模式 A：300/72 缩放渲染，统一 RGB，alpha 平铺白底，页级并行，jobs 限制线程。
- 模式 B：提取内嵌图片对象，按页序与对象序导出，文件级并行且文件内严格顺序；保留原始编码，写入 300dpi 元数据不重采样，不支持的编码跳过并告警。
- 失败：单文件失败记录错误继续，末尾汇总，有失败则退出码 1。

## 8. MCP 规格
子命令 mcp 使用 stdio 传输，暴露工具 convert_pdf，参数与 CLI 一一对应，返回 JSON 摘要含每个文件的图片数与错误。

## 9. 工程约束
- rustfmt.toml 设置 max_width 120，CI 执行 cargo fmt --check。
- CI 执行 cargo clippy --all-targets -- -D warnings。
- .cargo/config.toml 固定 build.target-dir 为 ./target，禁止外部构建。
- 构建脚本编译后执行 cargo clean 清理中间产物。
- 不产生任何日志文件，信息只走 stdout 与 stderr。
- 源码注释使用简体中文。

## 10. 特性分支与提交
- feature/scaffold：chore: 初始化 crate 骨架与工程约束
- feature/input：feat: 输入解析与文件匹配
- feature/rasterize：feat: 模式A 300dpi 栅格化输出
- feature/extract：feat: 模式B 内嵌图片提取
- feature/cli：feat: 命令行参数与退出码
- feature/mcp：feat: MCP stdio 服务与 convert_pdf 工具
- feature/docs-ci：docs: 文档与 CI 流水线
每个分支一个约定式提交，不 push，最后快进合并回 main。

## 11. 子 agent 分工与写作用域
- engine：Cargo.toml、build.rs、src/pdfium_ctx.rs、src/engine.rs、src/input.rs、src/naming.rs、src/render.rs、src/output.rs、src/meta.rs、tests/naming.rs、tests/input.rs
- extract：src/extract.rs、tests/extract.rs
- cli：src/main.rs、src/cli.rs、src/progress.rs、tests/cli.rs
- mcp：src/mcp.rs、skills/pdf-img-dump/SKILL.md
- lead：plan.md、agents.md、README.md、.gitignore、rustfmt.toml、.cargo、.github、scripts、集成与验收

## 12. 验收
- cargo fmt --check 通过。
- cargo clippy --all-targets -- -D warnings 通过。
- cargo test 通过。
- cargo run -- --help 列出全部参数。
- 冒烟：对 case/2026-11-12_Statement.pdf 执行两种模式并检查输出。
- 194MB 大文件仅手工压测，不进 CI。

## 13. 风险与兜底
- pdfium 预编译包下载失败时 build.rs 只告警不中断，运行期给出 vendor 路径与手动放置说明。
- 内嵌图片原始编码不可得时退回解码重编码为 PNG 并告警。
- 若 pdfium 无法获取，CLI 仍可编译，--help 与参数解析可用。

