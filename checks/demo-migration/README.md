# 全仓增量更新验收

普通 `page!` 共享菜单的电脑迁移记录包含生产链接尺寸、模拟栈峰值、发送字节和局部测量计数。[共享页面的电脑验收](unified-page.md)

框架采用 C。初次挂载时，应用声明可见输出及其依赖。事件按顺序修改业务状态，引擎用本帧涉及的源定位已挂载的读者。事务先检查几何、文字、命令范围和共享绘制资源，验证成功后一起发布。换行、命令数量变化、焦点或层结构变化超出局部事务能力时，当前模型直接进入 A。一次业务事件只执行一次。

应用中可以直接看 LVGL Profile 的经验滑块。它用一个 `reading(NodeKind::Slider)` 声明数值和百分比，事件调用字段的 `set`。经验值变化时，两项输出由同一份声明求值。IME 展示了另一种情况，一个可变对象的不同读者按各自的视觉修订号订阅。同一字段可以影响多个控件，也可以决定页面结构。[滑块声明](../../apps/lvgl-widgets/src/pages.rs) · [业务事件](../../apps/lvgl-widgets/src/lib.rs) · [IME 应用](../../crates/widgets/examples/ime_demo.rs) · [SDK 示例与契约](../../docs/sdk.md)

## 双板实测

两板各运行 26 个温度、亮度及布局帧批次，覆盖紧凑 10 控件、板上较大规模（U545 为 40，H743 为 100）及原业务页面。每板每档每批另取 30 个计时样本，共 4,680 个。下表使用原页面相同的两次变化，单位为 µs，从输入分发之前计至场景提交返回。A 与 B 取自同一轨迹、批次和显示配置的历史实板记录，C 用本轮最终固件重跑。[A/B 原始样本](../local-update/results) · [全部 A/B/C 分位数](results/abc-build.csv)

| 板与输入 | A P50 | B P50 | C P50 | C P95 | C 最坏 |
| --- | ---: | ---: | ---: | ---: | ---: |
| U545 温度 23.1 → 23.2 °C | 1,405.06 | 445.57 | 125.24 | 125.42 | 125.43 |
| U545 亮度 65 → 70% | 1,412.23 | 442.30 | 105.85 | 106.03 | 106.03 |
| H743 温度 23.1 → 23.2 °C | 528.35 | 206.18 | 43.73 | 44.38 | 44.48 |
| H743 亮度 65 → 70% | 573.83 | 235.20 | 38.40 | 39.12 | 39.24 |

亮度改为 70% 时，两板都声明 0 个节点、复制 0 个树节点、整树绘制访问 0 次，改写 2 条命令。同一帧的亮度往返仍依序处理两次输入，改写命令和发送像素均为 0。亮度归零使命令数量变化，两板都重新声明 26 个节点，U545 / H743 的 C 构建 P50 为 1,592.38 / 644.54 µs，A 为 1,410.14 / 568.20 µs。[U545 逐批计数](results/u545/c-counts.csv) · [H743 逐批计数](results/h743/c-counts.csv)

70% 那一帧的至呈现完成 P50 为 U545 1.552 ms、H743 17.783 ms。OLED 发送 23 个 I²C 数据字节并产生 4 次 STOP，H743 等待换帧的 P50 为 17.406 ms。诊断计数使用独立固件。312 份完整读回逐像素匹配 A/B 对照和主机参考。U545 每份 1,024 字节，H743 每份 384,000 个 RGB565 像素，两板原始 Flash 均已恢复并完整读回。[耗时及等待分项](results/timing-summary.csv) · [画面哈希](results/verified-frames.csv) · [U545 原始数据与恢复记录](results/u545) · [H743 原始数据与恢复记录](results/h743) · 六份回放 ELF（本地归档 `results/firmware.tar.gz`，未入库）

## 空间成本

| 生产回放 | C Flash | 比 A 增量 | C 静态 RAM | 比 A 增量 | C 栈峰 | 比 A 增量 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| U545 | 189,548 B | +16,344 B | 32,404 B | +64 B | 7,612 B | +648 B |
| H743 | 255,980 B | +23,032 B | 71,600 B | +64 B | 7,512 B | +804 B |

这是两个完整应用映像的差额。独立计数运行中，命令池峰值分别为 39 / 99 条，动态文字峰值均为 58 B。生产回放关闭诊断。[生产内存与历史版本](results/production-memory.csv) · [U545 计数](results/u545/c-counts.csv) · [H743 计数](results/h743/c-counts.csv)

单静态标签在打开路由 feature 后规划为 0 个绑定、0 个源。Flash 占用在 U545 为 86,340 → 86,340 B，在 H743 为 85,932 → 85,924 B。两板静态 RAM 均保持 2,624 B。两个 H743 ELF 中的 Reset 指令长度和段对齐有微小差别。另一组应用真正使用一个动态文字绑定，按需裁剪与强行编译全套适配器相比，两板分别少 15,148 / 15,092 B Flash，静态 RAM 均为 4,840 B。这两项实验证明了相应配置的成本边界。[无订阅对照](results/static-label.csv) · [一个订阅对照](results/active-label.csv) · 八份链接 ELF（本地归档 `results/footprint-elfs.tar.gz`，未入库）

## Demo、宿主和 SDK

| 入口 | 已验证的工作 |
| --- | --- |
| Settings、Terminal | 宽窄屏原始触摸覆盖 Dashboard、Settings、Diagnostics。另用 42 次计时与暂停/恢复，检查 38 次真实采样、环形缓冲跨界及停采。逐帧与从当前模型新建的页面比较命令和完整像素。[采样记录](results/terminal-samples.csv) |
| LVGL、Mono、独立 Theme | 16 个场景分别开关动画，共 302 帧。LVGL 经验滑块连续 3 次更新只改订阅者，页面构建和应用 painter 均为 0。Mono 数字与 IPv4 编辑各有只调用自己 painter 的帧。Mono 发布容量另测 86 帧，表格选中及波形命令变化的回退也保留在记录中。[输入、调用键与帧比对](app-replay/README.md) |
| Studio、Showcase、菜单 | Studio 的 11 页、Showcase 各页及共用菜单均按可见输出适配。316 条页面输入逐帧核对。Controls 中四个控件订阅同一数值，4 个指针移动批次均跳过整页构建。U545 直接绘制菜单按真实帧格式另核对 34 帧。[控件与回退清单](widget-pages.md) · [原始页面输入](results/widget-input.csv) · [OLED 回放](results/menu-direct.csv) |
| Alarms、编辑器、诊断、控件目录、IME、Web 宿主 | Alarms 16 帧、IME 60 次真实指针输入均与完整重建一致。IME 有 44 次保留原树，16 次因焦点、命令或文字度量变化回退。Chromium 30 个完整 Canvas 帧匹配原生参考。[逐项结果与复现](host-examples.md) |
| 文档站 WASM | 31 个交互示例 × 7 种显示配置。4,097 帧核对 RGB565 及 OLED 反白状态，生产站点载荷也用同一输入执行。A 的根构建 1,372 次，C 为 1,126 次，235 个实际改变像素的帧跳过了 A 需要的根构建。[各场景边界](doc-scenes.md) · [原始输入与帧哈希](results/doc-wasm.csv) · [发布文件校验值](results/doc-wasm-artifact.tsv) |
| 发布 SDK、模板及独立消费者 | 从 16 个发布包重建 vendor，核对 273 份 Rust 源码和清单，独立消费者 10 项通过，模板通过拖动、headless 与 ARM release 验证。[归档摘要](results/sdk-archives.csv) · [SDK 和浏览器日志](results/host-sdk-validation.log) |
| 板级产品入口 | U545 Mono 与 H743 Showcase、Studio、LVGL 生产 ELF 均在片内 Flash 限额内。S3 链接 Showcase、Alarms、LVGL 三份产品并核对映像自带的 ELF 摘要。QEMU Cortex-M4 的 8 个入口、24 个目标端完整画面匹配主机参考。本轮物理面板读回覆盖前述 U545/H743 同轨实验。[ARM 产品与配置](results/production-plans.csv) · [S3 产品](results/s3-products.csv) · [QEMU 画面](results/qemu.json) |

在仓库根目录运行 `python3 checks/demo-migration/verify.py` 可重新核对双板原始读回、归档二进制、Demo 帧记录，以及本轮站点发布文件的 SHA-256 和其中的 WASM。本轮站点发布文件归档（本地归档 `results/site-asset.js.gz`，未入库）

运行 `cargo test --offline --release --workspace` 检查工作区，独立应用回放、干净 SDK 和网站重建分别见上述链接。采样环回归通过 `cargo test --offline --release --manifest-path checks/demo-migration/app-replay/Cargo.toml --test terminal_samples` 执行。
