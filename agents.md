# agents.md

## 项目
本仓库是 Rust 编写的 pdf_img_dump，提供 CLI 与 MCP，把 PDF 转为 300dpi 彩色图片。

## 构建与产物
所有编译中间产物必须留在工程目录内的 ./target，禁止外部构建。
构建脚本在编译结束后执行 cargo clean 清理中间产物。

## 代码风格
rustfmt 最大行宽 120，提交前执行 cargo fmt --check。
CI 执行 cargo clippy --all-targets -- -D warnings，禁止放行警告。

## 注释
源码注释统一使用简体中文，覆盖公开 API 与关键流程。

## 日志
不产生任何日志文件，运行信息只通过 stdout 与 stderr 输出。
调试信息由 --verbose 控制级别。

## 提交
使用约定式提交，类型限 feat、fix、docs、chore、ci、test、refactor。
每个特性在 feature/xxx 分支上独立提交，未经允许不 push。

## 依赖
Cargo.toml 由 lead 维护，子 agent 不修改，engine 仅可调整 pdfium-render 与 image 的 feature。

## 测试
单元测试覆盖命名、补零、输入匹配与参数解析，冒烟测试只用 case 目录的小文件。

