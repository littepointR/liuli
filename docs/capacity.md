# 从组件声明生成固件容量

零堆应用可以随模型创建、删除和重排控件。固件为同时存在的最大视图保留内存。用业务 ID 生成稳定键，删除前一行后，其他行仍使用原键。

下面的视图允许最多八条连接。每条连接可以换成第三方包返回的复合组件。内置组件和外部控件包都实现 `liuli::component::Component`。

```rust
use liuli::component::{Bounded, Component, single};
use liuli::prelude::*;

fn connections(ids: &[u32]) -> impl Component {
    Bounded::<8>::rows(Key(20), ids.iter().copied(), |id| {
        let key = Key(100 + id);
        single(key, move |ui| ui.button(key, Props::new().text("Connect")))
    })
}
```

应用通过 `fn view(model: &Model) -> impl Scene`（或 `App::OUTPUT_VIEW`）返回整页声明。例如，`scene(Key(1), Props::new(), connections(&model.ids))` 把上面的组件挂到根节点。容量示例直接读取该应用入口。静态组合可用 `AppType::view(&model).static_demand().unwrap()`，含作用域布局的应用可在宿主使用 `liuli::scene::capacity_full_for::<AppType>(&model, viewport)`。视图或控件读取字高时，用 `capacity_full_with_fonts` 传入实际字体。对产品支持的各个视口分别推导，合并节点、辅助池和节点种类的峰值。开启 `output-routing` 时，`FullDemand::report()` 与 `--plan-aux` 还会推导 `MAX_PROPERTY_BINDINGS`、`MAX_OUTPUT_SOURCES`、`USED_OUTPUT_*`、`OUTPUT_PALETTE`、`OUTPUT_SELECTORS` 与 `OUTPUT_ANIMATION_TAIL`，仅保留实际使用的输出源与适配器。固件、模拟器和控件包使用同一个视图。以下命令在离线 SDK 根目录运行。

```sh
python tools/build-ui.py --app device-ui/Cargo.toml --plan-only --offline
python tools/build-ui.py --app device-ui/Cargo.toml --offline -- --release
python tools/build-ui.py --app device-ui/Cargo.toml --offline --action run -- --example preview -- --headless
python device-ui/board/build.py --profile basic --offline --out target/starter
```

| 声明 | 峰值计算 |
|---|---|
| 元组、定长数组 | 同级子树求和，深度取最大值 |
| 容器、根节点 | 加一个节点和一层 |
| `Option<C>`、`Either<A,B>` | 包含可选项，互斥项按每种资源分别取最大值 |
| `Bounded::<N>::rows` | 行组件容量乘业务上限 N |
| `VirtualRows::<RECORDS, ROW_HEIGHT, MAX_VIEWPORT>::rows` | 按最大视口、行高、部分可见行和预加载行计算，受记录总数限制，另计滚动容器和两个占位节点 |

若过渡时要同时显示两页，应把它们声明为并存子树。通用叶子允许运行时选择节点种类，每叶保守预留一个文字槽。业务数量或视口超上限时，事务返回 `ItemLimit`，`build_failure()` 提供页面和键。上次提交的树和命令继续有效。应用修正模型后可再次提交。

构建配置作用于整份固件。宿主规划器默认可遍历 **4,096** 个同时存在的节点，目标固件按产品推导出的峰值分配。节点索引上限也是 4,096（`LIULI_MAX_NODES > 250` 时自动启用 `liuli_wide_slots` 切换为 `u16` 槽位索引），也可配合 `virtual_list` 虚拟化支撑更多记录。双树支持失败恢复，运行时删除控件会腾出槽位，已链接数组保持固定大小。初始化引擎时，编译器校验产品已提供应用计划。宿主测试可在开发依赖显式启用 `host-testing`，以便同一测试二进制运行多种正常和故障场景。MCU 固件始终要求产品计划。单节点控件可以用 `component::single(key, |ui| ...)` 直接接入，包括需要设置 revision 或装饰的控件。选择器、下拉框、表格和页签布局也有 `liuli_widgets::components` 接口，以选项数、行数等业务值推导。新复合控件使用 `container`、`leaf`、`text_leaf` 和组合器；底层实现也可自行实现 `Component` 并负责其峰值声明。

作用域布局用 `layout(key, props, |ui| ...)` 返回一个场景。添加有业务上限的组件用 `ui.show(Bounded::<8>::rows(...))`。规划时即使迭代器为空，也会计入八行的完整容量。改变树结构的互斥分支用 `ui.variant(current, &[...])`，可并存的条件子树用 `ui.optional(visible)`。宿主枚举所有声明的分支；普通 Rust 的 `if` 适合仅修改色彩、文本等值的条件。Tabs 从注册的页面表遍历每个内容页，虚拟列表计入部分可见行和预加载。固件编译剔除宿主遍历状态。构建多种屏幕尺寸或可切换多个应用的桌面程序时，对各场景的需求逐项取最大值。

在 `fixed_page!` 的声明里，编译器只为显式使用非默认范围的节点生成只读记录。例如一页有 100 个普通标签和两个滑块，两个滑块分别声明 `-20..=80`、步长 `5` 和 `1..=9`、步长 `2`，页内就有两条记录。标签没有范围记录。采用固定范围规划的固件中，草稿树和已挂载树的每个节点都为范围占用 **0 字节 RAM**，包括这两个滑块。树上只需共享当前页面的引用。只使用默认范围时，页面的范围表也是空的。整块固件的 RAM 还受这些共享信息和结构体对齐影响。

产品最多有 255 种非默认范围时，相同的上下界和步长在固件只读字典中存一份，页记录保存声明位置和字典编号。超过 255 种时，每条页记录直接保存其范围。引擎按当前页面和稳定键读取范围，因此两个页面可以让同一个控件键使用不同的上下界。读取已挂载节点的范围用 `tree.numeric_range(slot)`，需要完整绘制属性时可用 `tree.with_props(slot, |props| ...)`。

可能在运行时改写范围的输出、普通动态构建回调，以及借用相同字段存放页签键的页面，会使产品使用通用节点存储。独立构造的 `StoredProps` 自带它所需的范围信息。在使用小字典的固件里，`StoredProps::try_from_props` 会拒绝字典以外的范围。应用如果通过普通构建器在运行时决定节点范围，可在 `[package.metadata.liuli.capabilities]` 显式设置 `fixed_ranges = false`。

板包读取自身的视口和功能配置。单独检查 S3 竖屏 Widget Demo 容量可以运行 `python tools/build-ui.py --app liuli-widget-demo/Cargo.toml --app-features enhanced --plan-only --plan-arg showcase --plan-arg 240 --plan-arg 536 --offline`。SDK 中的桌面 Widget Demo 则覆盖 Showcase、Studio 和两种屏幕。开发者可用 `--action run` 或 `--action test` 在同样的容量下运行回放。独立示例可用 `--plan-example` 指定其宿主规划入口。

绘制命令数、动态文字字节、图层像素和业务模型数组有各自预算。一个自绘节点可以输出多条命令，这些预算独立于节点树。

默认容量示例为 `examples/capacity.rs`。多包工作区可在每个包的 `[package.metadata.liuli]` 中设置独立的 `capacity-example` 名称，避免 Cargo 在同一输出目录生成同名可执行文件。

本次参考构建的实际静态容量如下。桌面组合程序覆盖两个应用和两种屏幕，独立固件只计入所选应用与该板的视口。

| 产品 | 节点 | 深度 | 文字槽 |
|---|---:|---:|---:|
| S3 Widget Demo Showcase，240 × 536 | 65 | 10 | 45 |
| H743 Widget Demo Showcase，800 × 480 | 65 | 10 | 46 |
| H743 Studio，800 × 480 | 65 | 8 | 38 |
| U545 Mono，128 × 64 | 58 | 10 | 33 |
| LVGL Widgets（320×240 至 1024×600） | 82 | 8 | 48 |
| Cortex-M 终端（历史基线） | 44 | 8 | 23 |
| S3 告警（历史基线） | 29 | 4 | 24 |

## 标签、滑块与属性绑定

`page!` 的固定声明和 `fixed_page!` 使用同一套只读表。全部原生节点都能嵌套声明。动态分支、组合控件和有界列表则通过 `Children` 构建；主机规划遍历备选分支和列表的最大行数，取峰值而非初始画面的节点数。[页面 DSL](sdk.md#页面-dsl节点绑定和动作)列出了属性、事件和列表样本的写法。

启用 `output-routing` 后，普通页面在构建回调中把 `values` 传给 `liuli_widgets::bind!`。这个标签同时绑定一个数值字段和一个 `Rgb565` 字段，滑块和标签共用数值来源。

```rust
use liuli_widgets::bind;

ui.label(Key(4), Props::new()
    .text(bind!(values, Input::Brightness, "{:>3}%"))
    .fg(bind!(values, Input::TextColor)))?;
ui.slider(Key(5), Props::new()
    .range(0, 100, 1)
    .value(bind!(values, Input::Brightness)))?;
```

改变 `TextColor` 只更新前景色，背景和强调色继续使用控件声明的值。需要同时改变三种颜色时，`.palette(bind!(values => &COLORS))` 接受通过 `output!(palette(...), ...)` 声明的颜色组。一个控件可以同时拥有文字或数值绑定和一个颜色绑定。

固定页面声明 `inputs: Input;` 后可以直接写 `Label(READOUT) { text: "{brightness:>3}%"; fg: text_color; }`。模型值在挂载和更新时读取。把 `value: brightness;` 换成 `value: 50;` 即可使用固定值。

`fixed_page!` 按嵌套声明计算节点数。`for i in 0..COUNT` 在编译时展开，重复块本身不占节点。声明里有几项绑定，固件就保存几项程序引用和目标位置。没有绑定的节点不占这两张表。每个实际使用的来源只保存覆盖本页绑定数的订阅位。局部提交预算不足时，页面仍能挂载并在变化时完整更新。

## 选择产品能力

Cargo 特性 `output-routing`、`owned-images`、`layers`、`layer-pool`、`multitouch`、`complex-text`、`text-field`、`overlays`、`surfaces`、`part-painters`、`interactions`、`layout-plus`、`grid-tracks`、`responsive-grid`、`bitmap-pivot`、`scroll-coord`、`scroll-copy`、`sparse-repair`、`controlled-scroll`、`mono`、`misc-fixed`、`widget-behaviors`、`drivers`、`platform-blend`、`inspector`、`input-trace`、`replay-reference` 可以按需分别启用，`enhanced` 与 `mono-design-system` 提供常用预设，`design-system` 组合完整第三方设计系统扩展缝（背景缩放、色相/颗粒/混合模式由 `layers` 提供；径向/渐变描边与状态圆角插值由 `surfaces` 提供；悬停邻近与边缘滑动抢占由 `interactions` 提供；`liuli` 默认仅启用 `drivers`）。启用 `part-painters` 后，主题和实例可用 `Button::parts().paint_with(&PAINTER)` 注册静态 `PartPainter`；自绘控件可通过 `WidgetGeometry::with_behavior` 注册 `WidgetBehavior`。回调获得部件角色（含 `Background` / `Foreground`）、实测边界、当前状态和受裁剪的画布。渲染后端可通过 `Engine::present_with_accel` 和 `poll_dma_with_accel` 注入 `DrawAccel`。

可用 `AuxDemand`（`effects`、`part_styles`、`part_states`、`theme_overrides`、`layout_extras`、`overlays`）与 `python tools/build-ui.py --plan-aux` 估算辅助池容量，并在 `[env]` 中单独调优 `LIULI_MAX_EFFECTS` 等可选预算。

`MAX_PART_STYLES` 是场景中不同样式的槽位数；`MAX_PART_STATES` 是每份样式所需的最大「部件、状态」组合数。两者独立：主题和页面分别设置同一个手柄按下时的填充、描边，只用一条状态规则。默认每份样式可容纳 6 条规则；产品计划为 0 时不保留规则数组。挂载时超过任一预算均返回 `BuildError::PartStyles`。

`MAX_THEME_OVERRIDES` 是一份主题中通过 `ComponentParts::merge` 覆盖的控件类别数。`ComponentParts::from_defaults` 引用的静态默认表不占这个预算，多次覆盖同一类也只占一个槽。场景规划器记录已访问主题的峰值；应遍历产品支持的主题和局部作用域。没有提供该项的手写计划沿用全部 13 类的容量；超额的控件样式在装入场景时返回 `BuildError::PartStyles`。

产品可在 Cargo 配置的 `[env]` 中设置带 `LIULI_` 前缀的预算和开关。完整范围和独立预算默认值见[构建定义](../crates/core/build.rs)。

| 类别 | 参数 |
|---|---|
| 资源预算 | `MAX_NODES`、`MAX_DEPTH`、`TEXT_SLOTS_LIMIT`、`MAX_COMMANDS`、`MAX_TEXT_BYTES`、`MAX_DAMAGE`、`MAX_EFFECTS`、`MAX_ANIMATIONS`、`MAX_PART_STYLES`、`MAX_PART_STATES`、`MAX_THEME_OVERRIDES`、`MAX_LAYOUT_EXTRAS`、`MAX_MODALS`、`MAX_SPARKLINES`、`MAX_SPARKLINE_SAMPLES`、`MAX_PROPERTY_BINDINGS`、`MAX_OUTPUT_SOURCES`、`PLAN_MAX_NODES` |
| 0 或 1 开关 | `PLANNED`、`MASKS`、`SHADOWS`、`ICONS`、`PATHS`、`BITMAPS`、`VECTORS`、`TAB_INDICATOR`（滑动标记）、`SCROLL`（滚动物理）、`POINTER`、`REPEAT`、`METRICS`、`DMA`（引擎异步传输会话）、`OUTPUT_PALETTE`、`OUTPUT_SELECTORS`、`OUTPUT_ANIMATION_TAIL` |
| 位掩码裁剪 | `USED_NODE_KINDS`、`USED_CONTENT_ICON_KINDS`、`USED_OUTPUT_KINDS`、`USED_PALETTE_KINDS`、`USED_BEHAVIOR_KINDS`、`USED_WIDGET_KINDS`、`USED_OUTPUT_SOURCES` |
| 交互和布局 | `DRAG_THRESHOLD_PX`、`REPEAT_DELAY_MS`、`REPEAT_PERIOD_MS`、`SAMPLE_INTERVAL_MS`、`FRICTION_NUM`、`MAX_CUSTOM_CHILDREN`、`MAX_CLIP_DEPTH`、`FOCUS_HISTORY` |
| 字体与输入法 | `FONT_SLOTS`、`KERN_CACHE_SLOTS`、`IME_PREEDIT_BYTES`、`IME_DISPLAY_BYTES`、`IME_CANDIDATES` |

固定页计划按控件种类记录谁声明了内容图标。例如只有按钮声明图标时，编译器可剔除标签的图标测量和绘制。动态页面保留按运行时状态选择图标的能力。自绘控件可直接向画布绘制图标，这项能力由产品的 `ICONS` 开关控制。

减少动态效果是运行时偏好，静态开关决定内存布局。关闭指标后计数查询返回零。字体角色保留原有常量，扩展角色可用 `FontId::from_raw` 指定，使用 `with_slot` 前为该索引配置足够的槽位。检查器通过 `tree.text_cache(slot)` 读取文字缓存，趋势线池通过 `count()` 返回长度。

SDK 内的 `capacity-consumer` 使用独立控件包，验证增删、重排、弹层、错误恢复和千条虚拟列表。仓库的[链接探针](../checks/cost-probe/measure.py)比较同一程序五种配置的 Flash 和静态 RAM。

增强档可以按产品分别配置两代图层的内存与像素加速。[图层预算、固定块池与板级配置](layer-memory.md)
