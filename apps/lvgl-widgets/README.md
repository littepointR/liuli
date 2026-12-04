# 琉璃版 LVGL Widgets Demo

这个应用通过琉璃的公开接口实现 Profile、Analytics 和 Shop，供布局、控件、渲染器和板级输出做交叉验证。Profile 可以编辑姓名、密码和生日。Analytics 可以按压读数、横拖数据、纵向滚动至仪表。Shop 展示堆叠图和商品状态。顶部 Color 可切换配色。

在仓库根目录运行桌面版，窗口为 800×480。加上 `-- --slideshow` 可自动滚动并轮换页面，操作标签页会接管演示。

```sh
python tools/build-ui.py --app apps/lvgl-widgets/Cargo.toml --action run -- --release --features desktop
```

姓名字段使用应用自带的英文字体。默认启用的 `ime-zh-font` 会在主字体缺字时查找 16 px 的 Noto Sans CJK SC 输入法子集。它包含 1,668 个字形，可显示“你”“张”“王”“李”“明”等字。两套字体都缺少的字显示为主字体的缺字符号，编辑器仍保存输入的原文。

这个只读 LF4 子集占 204,108 字节。其他应用可单独启用 `liuli-widgets/ime-zh-font`，并调用 `FontSet::with_fallback(liuli_widgets::ime::ZH_BODY16)`。小容量配置可关闭演示应用的默认特性，例如桌面验证使用 `python tools/build-ui.py --app apps/lvgl-widgets/Cargo.toml --action run -- --release --no-default-features --features desktop`。对应的 SIL OFL 1.1 许可证和完整字符清单位于 `liuli-widgets` 发布包的 `fonts/ime/FONT-LICENSE.txt` 和 `fonts/ime/ime_charset.txt`。

## 语言、字号和输入

启用 `international` 可在整页切换简体中文（`zh`）、阿拉伯语（`ar`）和用于检验空间的长英文（`en-long`）。`--size` 接受像素宽高，`--theme` 接受 `light` 或 `dark`。例如在 240×536 的竖屏窗口检查暗色大字阿拉伯语，或在 320×240 检查中文：

```sh
python tools/build-ui.py --app apps/lvgl-widgets/Cargo.toml --action run -- --release --features desktop,international -- --size 240x536 --locale ar --theme dark --large-text
python tools/build-ui.py --app apps/lvgl-widgets/Cargo.toml --action run -- --release --features desktop,international -- --size 320x240 --locale zh
cargo test --release -p liuli-lvgl-widgets --features international --test international
```

嵌入应用可以把同一份 `Presentation { locale, dark, large_text }` 传给 `Model::with_presentation(size, options)`。当 `options.uses_shaping()` 为真时向引擎传入 `options.shaped_fonts()`，其余配置使用 `fonts()`。普通字号的英文和默认 Cortex-M4 演示保留原有 LF4 路径。增强布局的四档字号是 16、14、20、28 px，大字配置对应 24、20、28、32 px。

阿拉伯语页面镜像布局、日历与价格列。文字经 Unicode 双向排序及 HarfRust OpenType 塑形，姓名框通过 `TextField::set_start_edge(LayoutDir::Rtl)` 将短文本贴右，超长内容随光标滚动。光标以视觉顺序移动，并支持平台输入法的预编辑、提交与取消。软键盘提供拉丁字母、数字、符号和模式键，平台输入法负责输入阿拉伯语等语言原文。中文使用按字形选择的可缩放字体。两份 OpenType 子集随 `international` 编译，共 510,356 字节，增强字体按需分配字形缓存。字体源来自固定上游版本，保留阿拉伯语连写所用的 OpenType 表。[DejaVu 源文件](https://github.com/lvgl/lvgl/blob/80ca777e37a2b176770726a02e07a6fb79ef0b39/scripts/generators/built_in_font/DejaVuSans.ttf) · [DejaVu 许可证](assets/DEJAVU-LICENSE.txt) · [Noto Sans SC 源文件](https://github.com/lvgl/lvgl/blob/80ca777e37a2b176770726a02e07a6fb79ef0b39/tests/src/test_files/fonts/noto/NotoSansSC-Regular.ttf) · [Noto OFL 许可证](assets/NOTO-SC-OFL.txt)

## Cortex-M4

在仓库或解压后的 SDK 根目录运行 Cortex-M4 版，打开浏览器即可操作 320×240 的来宾画面。回放模式保存九个检查点，覆盖三页、生日弹层、营收组选中、仪表，以及姓名软键盘打开、预编辑和提交后的画面。

```sh
python3 tools/qemu/run.py --demo lvgl --live --open
python3 tools/qemu/run.py --demo lvgl
```

琉璃回放逐像素比对 Cortex-M4 的增量绘制与同应用主机全量重绘。另有原版 LVGL 9.6.0 的 C 程序，可以在同一块模拟板运行三种分辨率（320×240、800×480 和 240×536），作为独立的功能和外观参照。两套实现分别使用自己的渲染器和字体。[板卡、依赖及全部 Demo](../../tools/qemu/README.md) · [本应用的原始输入](traces/qemu.trace)

头像、商品图和表针来自固定版本的 LVGL Widgets Demo。打包的 RGB565 图像带 4 位透明度，内置字体另附许可证。[上游源码和原图](https://github.com/lvgl/lvgl/tree/80ca777e37a2b176770726a02e07a6fb79ef0b39/demos/widgets/assets) · [LVGL 许可证](assets/LVGL-LICENSE.txt) · [字体许可证](assets/FONT-LICENSE.txt)
