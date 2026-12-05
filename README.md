<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/logo-banner-light.svg">
    <img alt="琉璃 liuli 1.0.0 — 零堆嵌入式 Rust GUI 框架" src="docs/assets/logo-banner-dark.svg" width="760">
  </picture>
</p>

<p align="center">
  <a href="docs/site/index.html"><b>交互式文档与控件游乐场 (HTML)</b></a> ·
  <a href="docs/manual/index.md"><b>工程师手册源码 (Markdown)</b></a> ·
  <a href="docs/qualification.md"><b>真机验收记录</b></a> ·
  <a href="docs/capacity.md"><b>静态容量推导</b></a>
</p>

**琉璃 (`liuli`) 1.0.0** 是一套面向资源受限嵌入式设备与工业人机界面的纯 Rust `#![no_std]`、零 `alloc`、全安全（`#![forbid(unsafe_code)]`）保留树 GUI 框架。在同一份 `App::view` 声明下，平滑覆盖 **128×64 单色 OLED / E-Ink**、**240×536 竖屏 QSPI AMOLED** 以及 **800×480 STM32H7 RGB 双缓冲工业屏**，提供可独立裁剪的桌面 SDK 与参考板固件包。

> [!TIP]
> **浏览器直玩全部真实控件与七种物理屏效**：打开 [`docs/site/index.html`](docs/site/index.html)，内嵌实时 WebAssembly `liuli` 内核驱动 **33 组交互实验台**，支持在 **IPS RGB565 / AMOLED / 圆形 GC9A01 / 4bpp 灰度 / 0.96" I²C OLED / ST7565 液晶 / E-Ink 墨水屏** 间实时切换并检验 1 KiB 显存与脏带传输；运行 `python tools/build-docs.py --check` 即可零依赖全量校验。

| 专题入口 | 内容 |
|---|---|
| [交互式工程师文档门户](docs/site/index.html) | 33 组实时 WASM 控件与内核游乐场、7 种屏幕光学渲染与 `⌘K` 全文搜索 |
| [工程师手册 (Markdown)](docs/manual/index.md) | 40 篇体系化手册：页面 DSL、核心架构、20 类控件图鉴（含专有属性与 DSL 语法）及硬件移植 |
| [容量推导与按需裁剪](docs/capacity.md) | 动态组件的业务上限、独立控件包与产品构建 |
| [框架契约与局部更新](docs/framework-contract.md) | 增量输出路由、字段所有权、原子提交与预算验收 |
| [图层内存与块池](docs/layer-memory.md) | 离屏图层像素预算、固定块池与 2D 加速配置 |
| [Widget Demo 全控件演示](docs/widget-demo.md) | 直接运行桌面程序，或刷入独立的参考板演示固件 |
| [LVGL Widgets 对比应用](apps/lvgl-widgets/README.md) | Profile / Analytics / Shop 三页对照、多语塑形与 QEMU 参考 |
| [LVGL 能力验收计划](docs/lvgl-widgets-capability-plan.md) | 对照 LVGL 9.6.0 的分阶段能力与验证矩阵 |
| [独立 SDK 与组件教程](docs/sdk.md) | 离线安装、应用模板、控件、主题、字体、回放和事务恢复 |
| [FK743M2-IIT6 排针版与 5 寸 RGB 屏](docs/fk743m2-iit6.md) | ST HAL + LL 与 Embassy 双后端，800 × 480 横屏 Widget Demo、J-Link 烧录和整帧像素校验 |
| [Waveshare ESP32-S3 参考板](docs/waveshare-s3.md) | 构建、分区、烧录、输入、接线与恢复 |
| [NUCLEO-U545RE-Q 与 I²C OLED](docs/nucleo-u545re-q.md) | ST LL、128 × 64 单色显示、B1 按键、ST-LINK 自动回放 |
| [QEMU 模拟板](tools/qemu/README.md) | 29 个模拟板配置各有板目录，如 [MPS2 AN386](boards/mps2-an386/board.toml) 和 [Virt RV64 RAMFB](boards/virt-rv64-ramfb/board.toml)。`tools/qemu` 启动回放，[跨板验收](checks/qemu/README.md) 核对画面和性能计数 |
| [硬件与发布记录](docs/qualification.md) | 测量边界、实板结果和 1.0 验收状态 |
| [底层架构](docs/architecture.md) | 树、布局、按条带绘制、按需零代价约束与 DMA |

---

## 常用构建与无头回归命令

使用 Python 3.11 或更新版本，在仓库或解压后的 SDK 根目录运行 `python tools/check-ui.py`，即可离线回归控件、焦点框、告警触摸流程、长按、输入法和诊断工具。加上 `--screenshots shots` 可保存本次控件画面。三平台打包 CI 执行相同命令。[编写自己的回放](docs/sdk.md#无人值守的-ui-回归)

```powershell
# 运行完整的桌面 Widget Demo 原生预览窗口（加 `--web` 启动浏览器预览）
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release

# 全套无头 UX、多屏幕尺寸、真机轨迹回放回归
python tools/check-ui.py --screenshots target/ui-shots

# 仅推导应用所需静态容量（node / depth / text_slots / aux）
python tools/build-ui.py --app apps/settings/Cargo.toml --plan-only --offline
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features enhanced --plan-aux --offline

# 验证字体资产、离线 i18n、Figma Token / diff 工具与文档门户检查
cargo run -p liuli-fontpack -- verify --project apps/alarms/assets/fonts.toml
python tools/liuli-i18n.py --self-test
python tools/test-figma.py
python tools/build-docs.py --check
```

---

## 1.0.0 核心特性概览

- **`.bss` 零拷贝静态存储与双树原子回滚**：预分配两棵保留树与单份命令列表（启用 `layers` 时为双缓冲命令列表；迁移后 2 节点极简探针 Flash **`98,744 B`**、`.bss` **`3,024 B`**、**`.data = 0 B`**，静态标签路由零绑定基准 **`85,932 B`** H743 / **`86,348 B`** U545 Flash、**`2,624 B`** `.bss`），建树溢出通过 `BuildError` 原子回滚保护现有界面与焦点。
- **声明式页面 DSL 与字段路由局部更新 (`output-routing`)**：通过 `page!` / `fixed_page!` / `interactions` 与 `output_sources!`、`output_pages!`、`liuli_widgets::bind!` 在编译期展开静态固定页表或受控动态构建器（无运行时解释器），仅重算受影响输出并在事务校验后原子发布；完整语法见 [页面 DSL 与数据绑定](docs/manual/features/page-dsl.md)。
- **Pay-for-Use 编译期按需裁剪**：`--no-default-features` 下零额外成本（`liuli` 默认仅启用 `drivers`）；可独立按需选用 `output-routing`、`mono`、`layers`、`layer-pool`、`overlays`、`surfaces`、`part-painters`、`interactions`、`layout-plus`、`grid-tracks`、`responsive-grid`、`bitmap-pivot`、`scroll-coord`、`scroll-copy`、`sparse-repair`、`misc-fixed`、`mono-design-system`、`design-system`、`multitouch`、`complex-text`、`enhanced` 以及细粒度 `LIULI_*` 预算开关。
- **完备的商业级控件与 `1bpp` 自适应降级**：涵盖标准基础交互、定点小数 `SpinBox` / PIN / IPv4 / Hex / `RangeSlider`、响应式滚筒/内联 `DatePicker` / `Calendar` / `TimePicker` / `WeekdayRepeat`、富文本与内置中文拼音/T9软键盘、遥测/面积/堆叠/水平条/环形/示波器/矩阵图表、千条 `virtual_list`、`Tabs`、`Menu`、HMI 网格/树/向导、`QrCode` 二维码与 `BottomSheet` 弹簧浮层，并针对单色 OLED/E-Ink 自动启用虚线/网纹/加粗与反色高对比方案。
- **全能型显示/触摸与 ping-pong DMA**：支持同步 `DisplaySink`、流式字节适配器与编译期所有权安全的双缓冲 `DmaCoordinator`（`AlignedBand`、Cache 清洗、`TeGate` 撕裂门、`wire_order` 自动转端序），内置 `St7789`/`Ili9341`/`Ili9488`/`Gc9a01`/`Rm67162`/`Ssd1306`/`Sh1106`/`St7565`/`Ssd1680` 与 `Gt911`/`Ft3168`/`Cst816`/`Xpt2046` 解码器。
- **全流程离线生产力工具链**：含 `LF4` 位图字体流式缓存（`BlockCache` 实测热滚动 0 B 读盘）、`L565` v2 RLE 流式位图、`liuli-i18n.py`、`liuli-figma.py`（W3C Token、Auto-Layout 转 Rust、RGB565 差分）及确定性 `.trace` 真机串口导出回放闭环。

---

## 专题与原始技术规格归档

- [架构概览与按需裁剪契约](docs/architecture.md)
- [可定制性与按需裁剪审计 (Cost Probe)](docs/customization-cost-audit.md)
- [LF4 字库格式规范](docs/font-format.md)
- [Event Replay 脚本格式](docs/replay-format.md)
- [Figma 离线设计协同工作流](docs/figma-workflow.md)
- [内存与传输历史预算基线](docs/memory-budget.md)

## License

Code is licensed under [MIT](LICENSE). Font atlas generated from SIL OFL 1.1 Noto Sans CJK SC ([FONT-LICENSE.txt](apps/settings/font-source/FONT-LICENSE.txt)).
