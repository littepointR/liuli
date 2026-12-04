# 页面状态、组合控件与局部更新

琉璃的普通应用声明视图、处理有序事件、修改模型。首帧建立订阅和命令范围。之后，框架按本批变动的字段找到已挂载输出，检查布局、裁剪和命令范围，经校验才发布本次改动。导航或结构改变时，从同一份声明重建。构建失败后的重试使用已有模型，已处理的业务事件只执行一次。[框架契约](../../docs/framework-contract.md) · [SDK 应用源码](../../templates/device-ui/src/lib.rs)

## 应用实际写法

SDK 模板中的亮度更新使用下面的写法。亮度消息修改一次字段，数值标签和滑块各自在视图中声明自己使用的字段。框架能在值相同的批次跳过两个输出。更换主题时，模板的结构投影决定何时重新求值。

```rust
// App::update 中的业务事件分支
Message::Brightness(v) => Input::Brightness.set(model, v),

// 固定页面中的读数标签和滑块
Props::<Label>::new().text(bind!(Input::Brightness, "{:>3}%")).fixed()
Props::<Slider>::new().value(bind!(Input::Brightness)).fixed()
```

库中的带读数滑块、开关行也直接接收字段绑定。文字格式、范围和显示方向随正常控件声明生效。SDK 验收包括实际打包源码、拖动、ARM 链接和浏览器加载。[复合滑块的业务调用](../../apps/lvgl-widgets/src/pages.rs) · [窄容器和反向拖动](bindings.md)

## 多页和复杂组件

- Mono 的 7 页和 Showcase 的 6 个标签页使用 `output_pages!` 描述页面选择器、共享字段和每页独立字段。不同页面复用同一物理位，绑定保留页身份。隐藏页状态写入模型，切至该页时挂载当前值。两个页面同槽同类型、共享字段重名、两套注册表占用同一模型都有独立反例。[Mono](../../apps/mono-demo/src/lib.rs) · [Showcase](../../apps/widget-demo/src/showcase.rs) · [库外消费者](../capacity-consumer/tests/page_sources.rs)
- 模型消息可能同时切页和写字段。即使新页字段恰好已有该值，框架也会观察业务回调前后的页面选择器并挂载一次。通过 `@layout` 还可以声明当前页内会改变结构的字段，例如插入额外行的展开标志。未声明的任意 Rust 读取不会自动生成依赖。读数单位、语言、字号等会影响显示时，须由相应输出或结构声明订阅。[独立测试](../capacity-consumer/tests/page_sources.rs)
- 一张表声明一个选中字段。单列表格从第 1 行跳到第 8 行时，16 个候选进行比较，执行旧、新两行的 4 个输出。两个表同时换选是 32 次检查、8 次输出。重复选择是 0 次检查、0 次输出。裁剪越过标签布局边界会回退。这个结果给出了大表的实际扩展成本。[完整键、画面与诊断](table.md)
- 应用属性改变命令数时回退整页。Mono 的按压动画有一个单独的编译期开关，仅处理单个动画叶末尾的一条自包含 Overlay 插删。U545 同源码开关对照中，该输入时点构建 P50 从 2,545.05 降至 470.99 µs，生产 Flash 增加 1,024 B，静态 RAM 相同，诊断栈峰增加 24 B。16 个时点 P50 之和减少 2.084 ms。这个测量运行在 U545 CPU 上，使用 320×480 逻辑场景；实际 OLED 和 H743 的显示测量见下节。[实板记录和关动画产品对照](../demo-migration/command-tail/README.md)

## 验收口径

- 原生应用对照 302 帧，Mono 按生产节点、命令与源预算另测 86 帧。两组在相同输入下逐帧核对完整命令和像素，同时与上一版相同输入的整屏哈希交叉核对。302 帧里有 67 帧整页参考发生构建而当前实现零构建；Mono 预算用例有 22 帧。Mono 的 176 ms 按钮反馈与 64 ms 表格换选都跳过了原先调用的无关 painter。[302 帧](results/apps-input.csv) · [86 帧](results/mono-plan-input.csv) · [预算和主机输入配置](results/mono-plan.env)
- 站点的 31 个 Demo 各跑 7 种显示配置，比较路由版、强制整页参考和发布的 WASM。4,156 帧完整 RGB565 一致，旧输入的 4,097 帧另行核对。表格实际触摸新增了 16 个无需整页构建的选中变化，较窄配置中的 8 帧用整页回退保证边缘像素正确。[站点逐帧数据](results/doc-wasm.csv) · [旧输入和发布摘要](results/doc-original-input.tsv)
- SDK 模板已使用字段绑定。直接声明 `ui.output` 与使用 `bind!` 的同源码对照具有相同的 2 个绑定、1 个输入和 24,544 B 静态 RAM。字段写法在 U545/H743 的 Flash 分别多 32/16 B。[模板成对 ELF 摘要](results/template-bindings.csv)

同一冻结版另外通过 470 项工作区测试、Showcase 桌面包 57 项测试、23 项打包 SDK 独立回归。桌面包内含 32 项 Showcase 场景测试，和工作区命令存在重叠。直接绘制菜单重放 34 帧 OLED 字节，编辑器与 IME 重放 60 次指针输入，IME 其中 44 帧沿用原树。原生 Widget Demo 的 316 帧另比对完整命令和像素。QEMU 上 8 个入口的 24 个目标端画面均等于主机参考，S3 三种应用完成实际链接并核验映像摘要。[工作区](results/workspace-tests.log) · [Showcase](results/showcase-desktop.log) · [SDK](results/sdk-validation.log) · [代码生成后的浏览器宿主](results/sdk-browser.log) · [直接绘制菜单](results/menu-direct.csv) · [编辑器与 IME](results/editor-ime-tests.log) · [Widget Demo](results/widget-input.csv) · [QEMU](results/qemu.json) · [S3](results/s3-products.csv)

## 同一输入批次的双板实测

本轮将 C 的生产、计时、计数固件分别烧到 U545 和 H743。A 整页和 B 子树取自此前实板保存的相同输入、时钟、规模和帧批次。每板每批计时 30 次，26 批、3 种规模，两板合计 4,680 个稳态样本。输入分发前开始计时，表中单位为 µs。小规模为 10 个节点，较大规模 U545 为 40、H743 为 100。下表取原业务页。[原始 A/B](../local-update/results) · [A/B/C 全量分位数](results/abc-build.csv)

| 板与输入 | A P50 | B P50 | C P50 | C P95 | C 最坏 |
| --- | ---: | ---: | ---: | ---: | ---: |
| U545 温度 23.1→23.2 °C | 1,405.06 | 445.57 | 124.57 | 124.76 | 124.76 |
| U545 亮度 65→70% | 1,412.23 | 442.30 | 104.75 | 104.94 | 104.94 |
| H743 温度 23.1→23.2 °C | 528.35 | 206.18 | 43.94 | 44.52 | 44.59 |
| H743 亮度 65→70% | 573.83 | 235.20 | 39.15 | 39.59 | 39.72 |

亮度到 70% 时，两板都声明 0 个节点，复制 0 个树节点，整树绘制访问 0 次，修改 2 条命令。到 0% 时命令数改变，C 完整构建 26 个节点，U545 的 C/A 为 1,604.86/1,410.14 µs，H743 为 648.77/568.20 µs。同帧多次采样仍按序分发，原始 CSV 记录每批事件个数。U545 的 70% 帧实际发出 23 个 I²C 数据字节，发生 4 次 STOP，至呈现完成为 1.555 ms。H743 至呈现完成是 17.783 ms，其中换帧等待 17.403 ms。DMA、换帧和 I²C 等待分列在原始数据中。计时与计数各读取 78 个整屏，两板共 312 份。两板原固件恢复后分别读回完整的 512 KiB 与 2 MiB 比对成功。[U545 原始记录](results/u545) · [H743 原始记录](results/h743) · [分项计时](results/timing-summary.csv) · [帧摘要](results/verified-frames.csv) · 六份测量 ELF（本地归档 `results/firmware.tar.gz`，未入库）

| Settings 生产固件 | A Flash / 静态 RAM / 栈峰 B | B Flash / 静态 RAM / 栈峰 B | C Flash / 静态 RAM / 栈峰 B |
| --- | ---: | ---: | ---: |
| U545 | 173,204 / 32,340 / 6,964 | 175,652 / 32,340 / 7,060 | 190,204 / 32,404 / 7,612 |
| H743 | 232,948 / 71,536 / 6,708 | 235,812 / 71,536 / 6,960 | 256,868 / 71,600 / 7,600 |

计数固件实测命令槽峰值是 U545 的 39 和 H743 的 99，文字池高水位均为 58 B。诊断固件包含采集缓冲，其 RAM 和栈分别记录，表中使用生产固件。[生产 ELF 测量](results/production-memory.csv)

## 空间预算和取舍

整机镜像和单一能力的对照回答不同的问题。静态标签的两板构建把绑定槽和源槽都裁为 0，打开路由 feature 后，U545 Flash 相同，H743 小 8 B，两板静态 RAM 都维持 2,624 B。含一个动态文字输出的应用在相同 RAM 预算下，只链接文字路径相对强开全部适配器省去 15,444/15,420 B Flash。此实验验证了当前产品计划中可裁剪的部分。[静态标签](results/static-label.csv) · [动态标签和链接符号](results/active-label.csv) · 八份对照 ELF（本地归档 `results/footprint-elfs.tar.gz`，未入库）

| 完整产品 | 源槽（上一版→本轮） | Flash 变化 B | 静态 RAM 变化 B |
| --- | ---: | ---: | ---: |
| U545 Mono | 32→10 | +3,040 | −272 |
| H743 Showcase | 21→7 | +1,484 | +176 |
| H743 Studio | 13→13 | +652 | 0 |
| H743 LVGL | 15→15 | +2,436 | 0 |

这些数是整产品的净变化，包含控件、引擎和容量计划的共同变化。Showcase 的绑定数从 7 升到 8，源槽下降没有带来整产品 RAM 减少。站点聚合了全部能力，最终 WASM 为 2,228,262 B，比上一版多 10,437 B。[前版产品](../demo-migration/results/production-plans.csv) · [本轮产品及配置](results/production-plans.csv) · 生产 ELF（本地归档 `results/production-elfs.tar.gz`，未入库） · [发布 WASM 摘要](results/doc-wasm-artifact.tsv)

当前取舍是保留同一条应用更新路径，按产品裁剪可用能力。对于使用率高的稳定属性，C 在两板能省去整页构建；对于布局、命令数或安全裁剪边界变化，保留 A 保证画面正确。互斥页面可共享运行时容量。高扇出的动态订阅仍有候选扫描成本，结构变化仍可能涉及整页。本轮数据没有检验更大表格的索引结构或静态模板生成，因而这两项没有进入公共接口。

在仓库根运行 `python3 checks/scoped-updates/verify.py` 可离线核对本轮保存的画面、原始样本、ELF 和站点快照，完整的实板输入与采集入口在[回放工具](../property-replay/replay.py)。参考端强制重建、取消高亮、窄栏切页和滑块限幅修复后的复测见[四项回归与双板实测](review-regressions/README.md)。
