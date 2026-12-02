# 琉璃离线 SDK

把 SDK 解压到空目录，保留 `.cargo/` 和 `vendor/`。安装 Python 3.11 或更新版本、Rust 1.100 和系统链接器后，从解压目录运行以下命令。第一条会构建模板应用并检验两帧画面，第二条会验证 Figma 代码生成、布局检查和像素比对。

```sh
python tools/build-ui.py --offline --app device-ui/Cargo.toml --action run -- --example preview -- --headless
python tools/test-figma.py
```

要打开交互预览或修改应用，请从 [SDK 使用指南](docs/sdk.md) 开始。控件示例、设计稿导入和组件文档分别见 [Widget Demo](docs/widget-demo.md)、[Figma 工作流](docs/figma-workflow.md) 和 [工程师手册](docs/site/index.html)。

无需实板即可在 [QEMU Cortex-M4](boards/qemu-m4/README.md) 上运行八个琉璃 Demo，包括可交互的 [Profile、Analytics 和 Shop](apps/lvgl-widgets/README.md)。参考板的接线、构建和回放说明见 [FK743M2-IIT6](docs/fk743m2-iit6.md)、[Waveshare ESP32-S3](docs/waveshare-s3.md) 和 [NUCLEO-U545RE-Q](docs/nucleo-u545re-q.md)。

框架代码采用 [MIT 许可证](LICENSE)。[内置点阵字库](liuli-widgets/examples/assets/FONT-LICENSE.txt) 和 [模板字体](device-ui/assets/FONT-LICENSE.txt) 均采用 SIL Open Font License 1.1。
