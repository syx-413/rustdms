# RustDMS - TDMS Converter Backend

`rustdms` 是一个用 Rust 编写的高性能 National Instruments TDMS (Technical Data Management Streaming) 文件解析库。该项目致力于提供快速、可靠的 TDMS 数据读取与转换能力，目前正扩展为后端转换服务。

## 项目愿景

将复杂的二进制 TDMS 数据转换为通用的数据格式（如 CSV, JSON, Parquet 等），并提供高效的后端 API 接口。

## 核心功能

- **高性能解析**：基于 Rust 实现，支持大文件的高效读取。
- **元数据提取**：完整提取 TDMS 文件中的组（Groups）、通道（Channels）及其属性（Properties）。
- **数据转换**：
    - [x] 数据读取与预览
    - [ ] 导出为 CSV (开发中)
    - [ ] 导出为 JSON (计划中)
- **跨平台支持**：支持 Windows, Linux 和 macOS。

## 快速开始

### 环境要求

- Rust (edition 2024)

### 运行示例

读取并显示 TDMS 文件信息（预览数据）：

```bash
cargo run
```

## 开发计划

- [ ] **CSV 导出模块**：实现 `src/converter.rs`，支持将通道数据导出为标准的 CSV 格式。
- [ ] **RESTful API**：引入 `axum` 或 `actix-web`，构建支持文件上传转换的后端接口。
- [ ] **性能优化**：针对超大型 TDMS 文件优化内存占用。

## 贡献

欢迎提交 PR 或 Issue。

## 许可

[MIT License](LICENSE) (或根据项目实际情况调整)
