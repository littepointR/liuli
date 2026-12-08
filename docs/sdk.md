# 从空目录使用琉璃 SDK

解压对应操作系统的 SDK 到空目录。桌面开发需要 Python 3.11 或更新版本、Rust 1.100 和系统链接器。SDK 内的 .cargo/config.toml 已指向随包供应的 Cargo 源。保留该目录和 vendor，然后在 SDK 根目录运行：

~~~
python tools/build-ui.py --offline --app device-ui/Cargo.toml --action run -- --example preview -- --headless
python tools/build-ui.py --offline --app device-ui/Cargo.toml --action run -- --example preview
~~~

第二条命令默认打开原生桌面模拟窗口（传入 `--web` 时启动浏览器预览并打印本机地址）。第一条命令会用模板应用构建两帧，对照完整重绘。模板在 `device-ui/src/lib.rs` 实现 `App`，启用 `output-routing`。标签和滑块直接读取 `brightness`；拖动产生业务消息，`update` 通过 `Input::Brightness.set(model, v)` 确认新的亮度。页面声明布局，主题提供控件的默认外观。桌面和设备使用相同的键、布局和逻辑坐标。在 api/liuli/index.html 和 api/liuli_widgets/index.html 查看 API。

## 按模型字段更新控件

应用在模型上声明可订阅的字段。普通整数、布尔值、字符和实现 `ScalarKey` 的类型可以比较一帧前后的精确值。业务结构可以通过方括号声明并按引用读取。以下片段取自独立消费者，`Bay` 是应用自己的房间记录。

~~~rust
output_sources! {
    struct Fields for Panel {
        Packets: u32 => packets,
        Load: i16 => load,
        Armed: bool => armed,
        Room: [Bay] => room,
        Details: bool => details,
    }
}
const ROOM_TEXT: Output =
    text_output!([ref room = Fields::Room.source()], "{} {}", room.wing, room.number);
const LOAD_METER: Output = Output::progress(Fields::Load.source());
const ARM_SWITCH: Output = Output::toggle(Fields::Armed.source());
~~~

在页面的 `Children` 中调用 `ui.output(ROOM, props, values, &ROOM_TEXT)?` 挂载输出。事件处理函数用 `Fields::Room.set(model, room)` 写入新记录并返回变更。同一事件写多个字段时用 `Change::merge` 汇合。引擎对每个已挂载的受影响输出求值一次。多个字段变化后恢复到原标量值时可以跳过求值。借用的业务对象绑定会重新计算其输出，事务比较实际结果再决定是否写入。

如果同一个对象有多个独立读者，可以为每个读者声明精确投影。例如 `Keyboard: [ImeState] => ime @ ImeState::revision` 供键面使用，`Mode: [ImeState] => ime @ |s| s.mode() as u8` 供标题使用。通过任一投影的 `set` 或 `edit` 修改 `ime` 都会检查这个成员的所有已挂载投影。版本或枚举值保持相同时，相应输出跳过求值。版本需要覆盖该读者的每一次可见变化。一个事件同时修改多个模型成员时，还可以返回 `Change::Sources(Fields::MASK)`。[输入法示例](../crates/widgets/examples/ime_demo.rs) · [独立消费者回归](../checks/capacity-consumer/tests/projection_keys.rs)

结构依赖也可以声明。给 `OutputView::tracked` 传入 `layout_inputs!([details = Fields::Details.source()], details)`、`Fields::read` 和布局函数。修改房间记录时，框架可以直接跳过结构投影。语言、主题、单位和字号应列入读取它们的输出或结构声明。组合页面可用 `layout settings = SETTINGS_LAYOUT` 复用子页面的结构输入。已有 `OutputView::new` 接受可以读取整个模型的函数，引擎会在提交时比较其结果。

标签文字、滑块和进度条数值、静态开关状态、标签和按钮配色有局部提交实现。同一标签的文字和颜色可分别声明，通过 `ui.outputs(key, props, values, &[&TEXT, &COLORS])` 挂载。输出先写入事务，文字容量、换行、度量或命令结构变化时按当前业务模型重建。带动画开关在切换时通过完整提交启动动画。

`tools/build-ui.py` 根据可达声明规划源索引、绑定池与适配器。当前一组源可寻址 32 个字段，设备只为实际输出用到的编号分配源缓存。规划可用 `--plan-only --plan-aux` 查看。主机规划器逐页检查产品和固件 `[package.metadata.liuli.limits]` 中声明的节点、深度、文本与控件资源上限，并在生成绘制命令的规划样本上检查命令上限。超限错误列出应用类型、页号、资源名称、所需数和可用数。完整的设备应用在 `device-ui/src/lib.rs`，同节点多属性、独立逐像素参考及失败重试示例在 `capacity-consumer/tests/complex_outputs.rs`。

已有的组合控件可以在所属容器中通过 `ui.bind_output(key, values, &OUTPUT)?` 绑定刚建好的叶节点。组件组合 API 提供对应的 `bind_component!`。例如 Alarms 编辑页声明一个模型字段，同时驱动库里的仪表和数值编辑器。拖动时业务事件只写入一次阈值。

~~~rust
output_sources! {
    struct Inputs for Model { Draft: i16 => draft }
}
const METER_VALUE: Output =
    output!(value(NodeKind::Custom), [v = Inputs::Draft.source()], v);
const EDIT_VALUE: Output = Output::slider(Inputs::Draft.source());
~~~

仪表可以沿用其 `WidgetBehavior::paint`，主题也可以提供 `WidgetPart::Main` 和 `Foreground` 绘制。引擎在原来的命令范围内重放受影响叶节点，验证命令的数量、类型、边界及资源要求，再一次性发布这一帧。单次局部重放最多允许 `EDIT_LIMIT` 条变化命令（启用 `output!(widget(...))` 即 `liuli_output_widget` 时为 16 条，其余为 7 条），单个叶节点的最大命令跨度随 `MAX_NODES` 缩放（`<= 64` 节点时上限 511 条，`<= 128` 时为 255 条，4,096 节点时为 7 条）。超出任一预算会完整构建。换行、几何变化、依赖背景的效果以及需要启动的动画也可以触发完整提交。[Alarms 的声明及事件处理](../apps/alarms/src/lib.rs) · [Mono 的主题控件](../apps/mono-demo/src/pages.rs)

### 多页槽位复用与按行过滤

多页应用可用 `output_pages!` 在模型上列出跨页共享字段（`@shared`）、独立预留槽（`@reserve`）、页内结构输入（`@layout`）以及各互斥分支自己的 `output_sources!` 组，配合 `OutputView::pages` 实现页面切换与槽位复用。所有页共同复用 32 个逻辑源编号上限，页面切换时即使新页字段恰好保持原值，引擎也会重新挂载该页。[框架契约](framework-contract.md) · [多页局部更新验收](../checks/scoped-updates/README.md) · [独立消费者测试](../checks/capacity-consumer/tests/page_sources.rs)

对于多行表格或重复控件，可通过 `Output::when_key_changes(source, filter_fn)` 只重算受选中变化影响的旧行与新行；`liuli_widgets::SelectableTable`（`selectable_table!`）封装了这一按行过滤绑定。

大型页面可用 `OutputView::model` 借用业务模型完成挂载。应用返回字段变更时，当前页面里每个读取该字段的声明都要绑定，包含单位、语言或同一值的第二处读数。切页、未绑定读者、同时改变控件结构等情况返回 `Change::View`。直接读取模型的自绘、测量或布局回调可用 `App::custom_view_sources(model, key)` 声明字段依赖，默认依赖所有字段。在启用输出视图的页面，依赖发生变化时引擎会重新测量并损伤旧、新区域。动态键盘、编辑器和其他会改变绘制结构的控件可以沿用完整提交。[库外消费者的尺寸与像素回归](../checks/capacity-consumer/tests/complex_outputs.rs)

### 页面 DSL：节点、绑定和动作

用 `page!` 声明整页。`page` 自身就是根节点，默认填满视口。花括号表示父子关系，同级控件按书写顺序排列。宏在宿主编译期选择构建方式：只有固定节点、常量布局和可路由属性时生成只读固定页表；需要条件子树、运行时布局或组合控件时生成有作用域的构建函数。也可以用 `fixed_page!` 明确要求固定页。两个入口都使用 `output-routing`，设备不需要解释器。下面沿用设备模板的 `Input` 字段组（`Light: bool => light`、`Brightness: i16 => brightness`）和 `Message`：

```rust
page! {
    page CONTROLS {
        inputs: Input;
        theme: if light { Theme::LIGHT } else { Theme::DARK };
        Column {
            width: Fill;
            height: Fill;
            align: Center;
            Button(THEME) {
                text: "Theme";
                variant: Primary;
                activated => Message::Theme;
            }
            Label(READOUT) { text: "{brightness:>3}%"; }
            Slider(BRIGHTNESS) {
                range: 0..=100;
                value: brightness;
                changed(v) => Message::Brightness(v);
            }
        }
    }
}
```

在同一模块、页面声明之后的 `impl App for Device` 内写 `CONTROLS!();`，即可接入页面的 `ViewState`、`OUTPUT_VIEW` 和 `on_action`。应用提供 `Model`、`Msg` 和 `update`。`activated` 包含按键和旋钮激活；`changed(v)` 只在用户调节时产生消息。`value: brightness` 是从模型到滑块的单向读取，模型上报新值不会触发 `changed`。

`inputs` 和 `theme` 都可省略。不读模型的页面无需字段组；`theme: Theme::DARK;` 始终用暗色，不指定主题则使用原生默认值。用 `if` 或 `match` 在命名预设之间选择时，页面借用选中的预设。固定页还会比较预设的选择结果：例如 `theme: if brightness > 50 { Theme::LIGHT } else { Theme::DARK };`，亮度从 40 到 45 只更新相关输出，跨过 50 才因换主题重新挂载。若直接使用模型里的主题，或通过函数按字段构造主题，相关字段变化时会重新挂载。文字度量或绘制命令结构改变也可能触发完整构建。

| 声明位置 | 属性与含义 |
|---|---|
| 通用 | `width`、`height` 接受 `Fill`、`Fill(权重)`、`Content`、`Px(像素)` 或 `Length` 常量。`padding: 0` 或 `EdgeInsets`，`bg`、`border: (颜色, 宽度)`、`radius`、`smooth_corners`、`parts`、`visible`。 |
| `page`、`Column` | `dir`、`align_cross`、`clip_children`、`monochrome`；页面另有 `theme_id`。列支持 `gap`、`justify`；`align: Center` 同时设置两个轴，不能与单轴设置混用。普通列不自动加内边距。 |
| 叶控件 | `stack_align`、`fg`、`accent`；`palette` 同时拥有前景、背景和强调色。 |
| `Button`、`Label` | `text`、`icon`、`font`、`text_align`、`wrap`、`ellipsis`、`max_lines`、`fit_font`。`"{field:>3}"` 使用 Rust 的命名字段格式；`{{` 与 `}}` 显示花括号。按钮另有 `checked` 和 `variant`（`Surface`、`Primary`、`Secondary`、`Outline`、`Ghost`、`Danger`）。 |
| `Button`、`Slider` | `enabled`、`focusable`、`clickable`、`input`、`focus_ring: (颜色, 样式)`。滑块可声明 `range: min..=max;`、`step`（默认 1）和 `value`。 |

`text`、`value`、`checked`、`fg`、`palette` 可以直接订阅模型字段，例如 `fg: if warning { ALERT } else { ink };`。`Sparkline` 和采样型 `Custom` 的 `samples: history;` 借用 `SampleRing`。`widget: LeafUpdate::new().value(level).checked(alarm);` 把多个属性作为一个输出提交。已有程序可写成 `output: &PROGRAM;` 或 `outputs: [&BODY, &COLORS];`；目标节点类型必须一致，两个输出不能同时拥有同一属性。一个组合输出拥有整个叶节点的内容和配色。字段有多个投影时，用明确指定投影的 `Output`。

固定声明中的其他属性是常量。`page!` 也接受 `enabled: level > 0;`、`height: Px(row.height);` 等运行时属性。它们读取的字段变化时用最新模型重建；只被独立输出读取的字段仍可局部更新。运行时表达式能用 `model` 直接借用完整模型，此时任一字段变化都可能需要重建。显式值（包括零内边距）优先于主题默认值，当前绑定值最后生效。

可以省略控件键；需要从测试或应用定位、或在页面改版后保持身份时写 `Label(READOUT)` 这样的显式键。定长重复用 `for i in 0..COUNT { Label(Key(100 + i as u32)) { text: NAMES[i]; } }`。低层控件写成 `Native(METER) { kind: NodeKind::ProgressBar; props: METER_PROPS; }`，由完整的 `NodeProps` 决定外观。编译器检查键、父子关系和范围，并按实际使用量生成只读表。

全部原生节点都可以按 `NodeKind` 的名字直接声明：

| 用途 | 节点和示例 |
|---|---|
| 容器 | `Row`、`Column`、`Stack`、`Wrap`、`Grid`、`ScrollX`、`ScrollY`、`Modal`、`CustomContainer`。例如 `Grid { grid_cols: 3; … }`、`Modal { overlay_policy: OverlayPolicy::LightDismiss; … }`。 |
| 页签 | `TabBar { tab_layout: TabLayout::Columns(3); … }`、`Tab { text: "状态"; checked: active; }`、`TabPanel { active_tab: STATUS; … }`。`TabLayout` 在 `liuli::core::view`。 |
| 内容和输入 | `Label`、`Button`、`Toggle`、`Slider`、`ProgressBar`、`Sparkline`、`Custom`。`Toggle { checked: armed; toggled => Msg::Toggle; }` 的模型写入不会产生 `toggled` 消息。 |
| 布局与绘制扩展 | `size: (Fill, Px(24));`、`margin: EdgeInsets::all(2);`、`offset: (dx, dy);`、`constraints: (min_w, max_w, min_h, max_h);`、`surface`、`z_index`、`anchor`、`aspect_ratio`、`sticky`、`hit_slop`、`paint_overflow`、`revision`、`layout_motion`、`flow_collapse_y`、`layer_transform` 等调用对应的 `Children` 操作。`Grid { tracks: &BASE; breakpoint: &WIDE; … }` 使用现有轨道布局与可选断点。需要的 Cargo feature 与 Rust 构建器相同。 |

每个节点可同时声明不同动作：`activated`、`changed(value)`、`toggled`、`dismissed`、`swiped_left`、`swiped_right`、`long_pressed`、`adjusted(delta)` 和 `navigated(dir)`，右侧均为业务消息。`changed` 对应 `SetValue`，`adjusted` 对应相对步进 `Adjust`。动作仍取决于节点的输入角色，例如自绘二维控件可以设 `input: InputSpec::CANVAS_2D;`。未显式设置 `input` 时，声明长按和滑动处理器会启用相应的手势标志。

### 条件子树、有界列表和组合控件

```rust
page! {
    page RECORDS {
        inputs: Fields;
        theme: Theme::DARK;
        ScrollY {
            Column {
                if open {
                    for id in rows.iter().copied() bounded(3, |i| SAMPLE_IDS[i]) {
                        Button(row_key(id)) {
                            text: "记录 {id}";
                            activated => Msg::Select(id);
                        }
                    }
                } else {
                    Label { text: "已收起"; }
                }
                product_controls::Record { id: 3; }
                liuli_widgets::dsl::BadgeButton {
                    keys: [Key(500), Key(501), Key(502)]; label: TextRef::Static("详情");
                    badge_text: TextRef::Static("!"); badge_bg: theme.accent;
                } => |event: UiAction| decode_badge(event);
            }
        }
    }
}
```

- `if` / `else if` / `else` 选择子树。`match mode { Mode::A => { … } Mode::B => { … } }` 选择互斥页面；若模式要取出数据，用 `match selected variants([None, Some(SAMPLE)]) { None => { … } Some(id) => { … } }`。规划时覆盖备选，设备上只挂载当前分支。
- `bounded(MAX, sample_at)` 给出业务上限和仅用于主机规划的逐行样本。样本应有不同键并覆盖支持的内容尺寸。即使初始集合为空，规划器也会运行最大行数。若行只依赖数字索引，可写 `for i in 0..count bounded(MAX) { … }`。超出上限报告 `BuildError::ItemLimit`，保留上一棵已提交的树。动态行根使用稳定业务键；省略键的子节点以行键加声明位置偏移派生。为每行预留不重叠的键段，或给子节点显式业务键。重排不改变记录身份，挂载时会检查键冲突。
- 库内、第三方和应用自己的控件都写作 `ControlName { … }`。单键控件在块内写事件和 `output: &PROGRAM;`。含多个交互目标的控件可在块后写 `=> decoder;`：解码器接受 `UiAction` 并返回 `Option<Msg>`；返回 `None` 继续分发。整页共用的解码器写 `on_action: decode;`，签名为 `fn(&Model, UiAction) -> Option<Msg>`。两者都只生成消息，业务状态仍由 `App::update` 修改。

已有 `OutputView::pages` 或 `OutputView::tracked` 的应用可以保留路由和布局投影，用 `scene` 返回 `Scene`，或用 `children` 向现有容器写入带稳定键的子树。两种表达式都支持局部 `let`；`values:` 接收当前路由传入的 `OutputValues`。例如，下面的子树保留进度条的局部更新：

```rust
page! { children(ui) {
    values: values;
    Column(Key(40)) {
        width: Fill; height: Content;
        let bar_height = theme.control_height() / 3;
        ProgressBar(Key(41)) {
            props: theme.progress_bar(0);
            height: Px(u32::from(bar_height)); output: &LEVEL;
        }
    }
}}
```

`props:` 提供完整的 `NodeProps` 基础样式，节点内的显式属性覆盖它，输出值最后生效。命名动态页也可用 `NAME!(model(Fields::read));` 接入 `OutputView::model`：业务更新用 `Change::View` 表示结构已变，字段更新只通知订阅控件。需要在保留树和直接单色帧缓冲上共用菜单时，见[菜单 Demo 的 `page!` 声明](../apps/menu-demo/src/lib.rs)。

### 高层 UI 的覆盖范围

写页面时依次决定三件事：控件及其内容由哪段声明构建，哪些字段变化需要更新它，用户交互交给哪个消息或控制器。控件仍由提供它的库实现；应用无需为了使用 DSL 复制虚拟化、焦点、动画、输入法或布局算法。

| 功能 | 声明入口 | 验证位置 |
|---|---|---|
| 原生节点、布局、主题、绑定及九类 `UiAction` | 命名页、`scene`、`fragment`、`children`；`bind key => &OUTPUT;` 也可订阅组合控件内的叶节点 | [独立页面消费者](../checks/capacity-consumer/tests/page_dsl.rs) |
| 控件库的 75 个公开页面控件 | `ControlName(KEY) { 参数名: 值; … }`；启用 `liuli-widgets/output-routing`，各控件原有 feature 仍适用 | [公开参数契约](../crates/widgets/tests/page_widgets.rs)、[OLED 导航与表单](../apps/mono-demo/src/pages.rs) |
| 固定行高、可变行高的虚拟列表，表单尾部，页签的前后配件，弹层内容 | `slot!` 直接写子树；有几处内容参数就可传几个 slot。返回 `Component` 的控件仍使用自身的静态容量契约 | [手册的虚拟列表](../apps/manual-demo/src/lib.rs)、[告警](../apps/alarms/src/lib.rs) |
| Tabs、菜单、日期字段、响应式抽屉、底部面板，以及应用自己的组合控件 | `NavigationDrawer { controller: …; … }` 等具名控件；`=> decoder` 收到整个控件的动作，`include` 转发子树自己的动作 | [OLED](../apps/mono-demo/src/pages.rs)、[共享菜单](../apps/menu-demo/src/lib.rs) |
| 侧滑、下拉刷新、滚动协调、动画和页面过渡 | 节点上的 `apply:`、应用上的 `interactions`；动效仍由原控制器按同一时钟推进 | [主题页侧滑](../apps/widget-demo/src/theme_showcase.rs)、[OLED 动画](../apps/mono-demo/src/lib.rs) |
| 图表、二维码、富文本、编辑器和软键盘 | `QrCode`、`RichText`、`TextBox` 等直接按名称声明；仅提供画法的图表用 `Custom` 与 `paint` 关联模型和库中的画法。`pointer`、`text`、`transform` 可分别路由输入 | [IME 示例及指针回放](../crates/widgets/examples/ime_demo.rs) |

**所有控件使用同一种声明。** 用 `use liuli_widgets::dsl::*;` 导入控件库提供的名称，或按需导入 `liuli_widgets::dsl::Checkbox`。`Button(KEY) { … }` 和 `Checkbox(KEY) { … }` 的键和事件写在相同位置：

```rust
Column {
    Button(RESET) { text: "重置"; activated => Msg::Reset; }
    Checkbox(REMEMBER) {
        label: TextRef::Static("记住选择"); checked: model.remember;
        activated => Msg::ToggleRemember;
    }
}
```

遇到同名控件可以写完整路径，例如 `my_controls::Button(KEY) { … }`，或导入为另一个大写开头的名字。单键控件可以使用自动键。动态行根和 `children` 中需要显式键；内部自行派生多个键的 `AccordionHeader` 也需要显式基键。用 `keys` 或 `base_key` 指定一组键的控件按自己的契约传参；事件来自多个子键时，在 `}` 后写 `=> decoder;`。主题参数 `theme` 省略时继承。缺失、拼错或重复的属性在编译时报错。

| 类别 | 页面控件 |
|---|---|
| 选择、输入和数值 | `Checkbox`、`Radio`、`Dropdown`、`Roller`、`MultiLineEditor`、`Selector`、`NumberEditor`、`SpinBox`、`PinInput`、`Ipv4Input`、`HexInput`、`RangeSlider`、`ColorTempSlider` |
| 读数和文字 | `Meter`、`TickedSlider`、`SliderReadout`、`BadgeButton`、`Gauge`、`Spinner`、`RichText`、`MarqueeLabel`、`QrCode` |
| 日期和输入法 | `Calendar`、`DatePicker`、`TimePicker`、`DurationPicker`、`WeekdayRepeat`、`TextBox`、`SoftKeyboard`、`SoftKeyboardNodes` |
| 列表、表格和导航 | `VirtualList`、`VirtualListFill`、`VariableVirtualList`、`VariableVirtualListFill`、`DataTable`、`Tabs` |
| 表单和 HMI | `FormRow`、`AccordionHeader`、`TreeRow`、`WizardSteps`、`WizardStepsRow`、`Banner`、`EmptyState`、`SoftkeyBar` |
| 容器、控制器和作用域 | `Card`、`SurfaceColumn`、`ThemeScope`、`EffectsScope`、`ToggleRow`、`DateField`、`DateFieldOverlay`、`SelectableTable`、`TabsPanel`、`TabbedPages`、`Menu`、`NavigationDrawer`、`BottomSheet`、`RefreshIndicator`、`CollapsingHeader`、`SwipeDismiss`、`OverscrollGlow` |
| 浮层 | `Dialog`、`Toast`、`AnchoredPopover` |

```rust
VirtualList {
    keys: [LIST, BEFORE, AFTER]; count: 1000;
    row_height: ROW_HEIGHT; offset: model.offset; viewport: model.height;
    row: slot! { |index| from row_for_key;
        Button(Key(FIRST + index)) {
            text: "记录 {index}";
            activated => Msg::Select(index);
        }
    };
}
```

`row_for_key: fn(Key) -> Option<u32>` 把事件目标还原为业务行。只在行内声明事件时需要它。多参数 slot 的解码器返回元组，例如 `Option<(u32, u16)>`。解码器应校验当前有效的键；引擎只向已挂载的目标发输入。分发不遍历全部记录，也不再运行构建函数。行根用稳定键。需要在空数据时规划未来窗口的应用应提供最大记录数、视口和有代表性的行数据，或使用 `VirtualRows::rows` 的静态容量契约。

控件需要控制器时，用属性传入状态；例如 `BottomSheet { controller: &model.sheet; keys: KEYS; content: slot! { … }; }`。普通 slot 继承页面主题，`ThemedUi` 的 slot 继承控件实际使用的局部主题。回调的父容器不在首位时写 `slot! { |key, _| … }`。第三方用 `#[liuli::page_widget(name = Battery)]` 发布构建函数；返回 `impl Component` 的工厂用 `#[liuli::page_widget(component, name = Battery)]`；调用方导入后直接声明 `Battery(KEY) { … }`。从单个 `key` 派生多个内部键的构建器用 `#[liuli::page_widget(explicit_key)]` 要求调用方分配键段。

**复用带动作的子树。** 下面的函数可以在命名页、场景或另一个 fragment 中写 `include details(model, id);`。子树沿用调用方的输出读取器和主题，可以声明自己的 `inputs:` 或覆盖 `theme:`。省略的节点键派生自 fragment 的基键，挂载多个实例时应分配不相交的键段。

```rust
fn details(model: &Model, id: u32) -> impl Fragment<Msg, Theme> + '_ {
    page! { fragment::<Theme>(row_key(id)) {
        Label { text: "详情"; }
        if model.can_save {
            Button { text: "保存"; activated => Msg::Save(id); }
        }
    }}
}
```

带动作的 `scene` 同时实现 `Scene` 和 `ActionRoute<Msg>`，可从 `App::on_action` 调用 `.dispatch(event)`；带动作的 `children(ui)` 在成功挂载后返回一个解码闭包。需要分别构建和分发的可复用部分优先用 `fragment`。只被动作引用的 `let` 在解码时读取当前模型，不会把对应字段加入布局的订阅范围；只在构建时分配的文本和节点装饰也不会在解码时执行。

**接入控件交互。** 把 `interactions` 写在 `impl App` 内。只生成声明过的钩子。指针、滚动和手势返回 `Option<Msg>`，业务更新仍在 `update`；借用的文本可以直接传给编辑器并返回 `Option<Change>`。`text` 和 `transform` 自动用相同的键和守卫生成资格检查，因此它们的 `if` 只应依赖模型和目标键。

```rust
page! { interactions(m) {
    pointer(KEYBOARD, ev) => Some(Msg::Keyboard(ev));
    scroll(LIST, y) => Some(Msg::Scroll(y));
    text(EDITOR, input, _) if m.editing => Some(Fields::Editor.edit(m, |e| e.apply(input)));
    text_target(KEYBOARD) => EDITOR;
    animate(SHEET) => &mut m.sheet;
}}
```

| 交互 | 可用声明 |
|---|---|
| 输入与导航 | `action`（自行组合 `App::view` 时使用）、`back`、`pointer`、`transform`、`text`、`text_message`、`text_target`、`focus_lost`、`tab_key` |
| 滚动 | `scroll`、`scroll_controller`、`pre_scroll`、`overscroll`、`scroll_update` |
| 布局与绘制 | `layout`、`layout_committed`、`measure`、`layout_custom`、`paint`、`paint_override`、`sources` |
| 页面生命周期与双页转场 | `page_id`、`current_page`、`transition`、`build_page`、`page_restore`、`page_committed` |
| 动画与时钟 | `animate`、`animate_with`、`paint_only`、`animation_change`、`deadline`、`timer` |

参数顺序与 `App` 对应钩子相同，省去模型参数；同一钩子的匹配项按声明顺序处理。`text` 直接更新模型；未匹配的文本可通过 `text_message` 返回业务消息，交给 `update`。`layout` 自动启用自适应布局，声明嵌套滚动处理时自动启用相应回调。`apply: model.swipe_back.attach(interactive);` 在节点挂载后把该节点的键传给控制器。设备输入采集、显示驱动和绘制原语使用原有 Rust 接口。

[完整设备应用](../templates/device-ui/src/lib.rs) · [可运行的动态列表与组合控件消费者](../checks/capacity-consumer/tests/page_dsl.rs) · [属性和容量规划](capacity.md)

### 同一个控件有多个输出

Profile 页的滑块和浮动读数共用一条声明。控件提供外观和交互，应用把同一个字段传给滑块位置和读数。

```rust
liuli_widgets::slider_readout(
    ui, Key(67), 0..=100, 1,
    liuli_widgets::bind!(values, ProfileInputs::Experience, "{}%"),
    m.measurer(),
)?;
```

控件决定几何、节点种类和局部绘制方式。直接提交固定读数时，原来的两个位置参数现在写成一个二元组 `(value, text)`。绑定从同一字段产生滑块数值和读数，初次挂载和随后的提交共用该声明。独立标签可以在 `Props::<Label>::new().text(bind!(values, Input::Brightness, "{:>3}%"))` 中绑定文字，开关行直接接受 `bind!(values, Input::Light)`。事件处理调用 `ProfileInputs::Experience.set(model, v)`。这些绑定通过 `liuli-widgets/output-routing` 启用。[Profile 应用](../apps/lvgl-widgets/src/pages.rs) · [独立 SDK 模板](../templates/device-ui/src/lib.rs)

通用声明 `output!(widget(kind), [依赖], LeafUpdate::new()...)` 可以同时设置数值、范围、选中态、编辑段、文字、颜色和版本号。模型自绘通过原有的 `paint_model` 读取本次模型，画布的 `node_text_str()` 读取本次提交的候选文字。换行、布局、命令种类或数量改变，或事务空间不足时，引擎丢弃候选写入，使用同一份最新模型完整构建。已交付的业务事件只执行一次。历史曲线可直接绑定 `Output::samples`，采样内容写入已挂载的资源槽。[独立消费者的失败与重试回归](../checks/capacity-consumer/tests/complex_outputs.rs) · [监测曲线](../apps/settings/src/pages/dashboard.rs)

组合输出在每帧提供相同的字段时可以局部提交。条件分支增加或撤销某个字段时，引擎重建声明，因而取消高亮会恢复原配色，撤销文字覆盖会恢复原文字。改变栏内页签的选中态会同时协调父栏的指示条和滚动位置。滑块在挂载和后续更新时均使用声明的范围限幅。

## 无人值守的 UI 回归

在解压的 SDK 根目录用同一套桌面工具链执行以下命令。源码仓库也有相同入口，首次使用源码时先用 `cargo fetch --locked` 准备依赖。

~~~sh
python tools/check-ui.py
python tools/check-ui.py --screenshots shots
~~~

三平台打包 CI 会在空 Cargo 缓存下运行第一条命令。它直接驱动应用的输入、命中测试和单调时钟，比较增量渲染与完整重绘，同时覆盖 Widget Demo（240×536 与 800×480 及 7 条展台轨迹）、`liuli-sim` 变换测试、十页控件、焦点框四条边、告警与 S3 实板长按轨迹、输入法组合和故障诊断。失败会以非零状态退出，并输出失败的场景或断言。第二条命令还会保存控件画面。整个过程使用随包夹具，可以在没有浏览器、串口或开发板的构建机上执行。

为应用添加回归时，可以直接编写逻辑坐标和时间戳。例如下面的夹具在同一位置按住 900 ms。中间的 `tick` 在手指静止时推进时钟，供引擎触发长按。将轨迹交给 `replay_trace`，用应用模型断言目标条目、打开的页面或焦点，并启用逐帧像素对照。随包的 `liuli-alarms/tests/workflow.rs` 展示了如何在抬手前断言页面变化。

~~~text
liuli-trace 1
0 kind=down&v=0&x=92&y=389
800 tick
900 kind=up&v=0&x=92&y=389
~~~

桌面录制在 `# meta` 中保留初始尺寸与输入配置。`profile` 可使用内置名称、配置位的十进制数，或 `位值:拖动阈值像素:长按延迟毫秒:重复周期毫秒`。运行中切换配置的 `kind=profile&v=…` 使用相同的值格式。

桌面输入法组合期间的一次按下可能同时交付预编辑取消与指针按下。`42 composition cancel-first 1 -3 18` 表示在 42 ms 采样一次时钟，先取消预编辑，再于逻辑坐标 (−3, 18) 按下 1 号指针。`press-first` 表示先按下。同一时间戳的多条普通输入仍逐条采样。[轨迹语法](replay-format.md)

发生实板特有的问题时，可自愿将该次输入从串口导出，作为另一条夹具。随包的实板记录可以离线反复重放。要在参考板上测量像素计算或 QSPI 传输时间，可直接启动 `benchmark.bin`，它会自动执行固定输入和像素对照。[参考板录制和基准](waveshare-s3.md)

## 控件与主题

从 SDK 运行 `tools/bin/liuli-widget-demo`（Windows 使用 .exe）默认打开原生桌面模拟窗口（加 `--web` 启动网页预览），可操作琉璃功能展台，切换仪表、色盘、控件、布局、输入和图形页面。传入 `--studio` 可以进入便携录音台。桌面与参考板共用应用源码。[控件清单和运行方法](widget-demo.md)

用下面的命令启动控件目录，切换 Controls / Meter，操作选择器、数值编辑器和确认框。控件目录可独立从供应的控件包构建。

~~~
python tools/build-ui.py --offline --app liuli-widgets/Cargo.toml --action run --app-features output-routing --plan-example catalog -- --example catalog -- device-ui/assets/body.lf4
python tools/build-ui.py --offline --app liuli-alarms/Cargo.toml --action run -- --example preview -- liuli-alarms/assets/body.lf4
cargo test --offline --manifest-path liuli-alarms/Cargo.toml --release
~~~

| 控件 | 应用接入方式 |
|---|---|
| 按钮、开关、滑块、进度条、曲线 | 调用 Children 或 ThemedUi 上的对应构建方法。通过 UiAction 处理激活、切换和数值变化。 |
| 页签 | 用 `TabPage` 声明页面，`TabController` 统一生成页签栏、选择事件和当前内容页。`ThemedUi::tab_view` 提供常用布局。 |
| 虚拟列表 | `VirtualList` 接收非零行高、记录数、偏移和视口高度（可选 `.policy(...)`）。为每个数据 ID 提供稳定 Key，在 App::on_scroll 中更新偏移。 |
| 数值编辑、选择器、页签 | number_editor 产生 SetValue。selector 和 `Tabs` 使用调用方提供的选项键。应用保存选中项。 |
| 对话框、提示条 | `Dialog`（可选 `.presence(&p)`）使用模态焦点域和 Dismiss 动作。toast / ToastController 使用无焦点标签，显示时长由应用的时钟控制。 |
| 自绘 | Children::custom 建立节点，App::measure_custom 给出内容尺寸，App::paint_custom 可调用 WidgetCanvas::fill 或 bitmap。绘制使用相对坐标，框架负责裁剪。 |

组件本地状态可放在模型的 KeyedState<T, N> 中，按页面和稳定控件键查找。超容量返回 StateCapacity，保留旧条目。由组件在退出页面或删除数据后调用 retain 释放对应条目。

复合组件可以是接收 Children、键和主题的普通 Rust 函数或构建器结构体。liuli-widgets 中的 paint_meter、`Dialog` 和 `VirtualList` 是可运行范例。为复合组件的每个子节点提供稳定键。将决定自绘内容的值保存在 NodeProps 中，框架依据提交前后的属性差异决定损伤区域。

### 页签与内容页

每个 `TabPage<Id, Model>` 声明业务 ID、稳定控件键、可本地化的标题和构建函数。也可以通过 `with_icon` 指定图标。业务 ID 和键在组内唯一，控件键遵守整棵视图树的唯一性约束。应用模型保存选中的 ID。库在生成视图时只调用当前内容页的构建函数，输入通过同一份声明映射回 ID。

```rust
let pages = [
    TabPage::new(Page::Live, Key(11), TextRef::Static("实时"), live_view),
    TabPage::new(Page::History, Key(12), TextRef::Static("历史记录"), history_view),
];
let tabs = TabController::new(&pages, model.page)?;
tabs.view(column, [Key(10), Key(20)], model, theme)?;
```

在 `App::on_action` 中调用 `tabs.selection(action).map(Msg::SelectPage)`，并在更新函数中保存选中的页面。分离布局可用 `header_with` 放置标题和工具，配合 `panel` 把活动页放入裁剪视口或转场容器。检查器会显示 `TabBar`、`Tab` 和 `TabPanel`，以及内容区对应的页签键。

默认策略按字形、内边距、图标和触摸尺寸求宽；放不下时页签栏可以横滚。`TabLayout::Wrap { max_rows: 2 }` 按可用宽度换行，超过行数上限时回退为单行横滚。工具会按内容测量，空间紧张时页签另起一行。`Tabs::new(items, selected)`（可选 `.layout(TabLayout::Columns(n))`）是单独构建页签栏的入口。

左右键直接选择页签，顺序导航将一组页签作为一个焦点停靠点。旋钮按下后旋转预选，再按确认，返回键取消。焦点系统记住最近八个面板的子控件键，重新进入时恢复仍然有效的目标。记录和编辑值由模型保存。虚拟列表复用模型中的偏移，普通滚动视口可以用 `NodeProps::initial_scroll_offset` 恢复挂载位置。指示器使用作用域主题中的状态动效，支持本地覆盖和减少动态效果。

#### 控件架构与回归

布局引擎根据父约束和字体度量产生矩形。绘制和命中都使用布局产生的裁剪范围。控件库拥有语义、可选项与事件契约；应用声明页面、数据和业务更新。具有共同测量、输入或焦点语义的需求在相应库层实现，Demo 使用公开接口。修改这些契约时，用一个独立消费者测试及一条真实应用入口回放验证。页签回归同时覆盖临界宽度相差一像素、长标题、焦点、挂载和横滚；H743 验收比对范围包括顶栏标题及两侧操作。

### 多级菜单

给 `liuli-widgets` 启用 `menu` 特性。每个条目有一个在整棵菜单中唯一的 `u16` ID。分支借用子条目切片，叶子返回应用定义的动作。切片可以来自 Flash 中的常量，也可以由模型按需提供。条目支持图标、当前值、勾选和禁用状态。

```rust
use liuli::prelude::Key;
use liuli_widgets::{Menu, MenuItem, MenuState};

#[derive(Clone, Copy)]
enum Command { Silent, Normal }
const VOLUME: &[MenuItem<Command>] = &[
    MenuItem::action(2, "Silent", Command::Silent),
    MenuItem::action(3, "Normal", Command::Normal),
];
const SETTINGS: &[MenuItem<Command>] = &[MenuItem::branch(1, "Volume", VOLUME)];
const MENU: Menu<'static, Command, 2> = Menu::new(Key(10000), SETTINGS, "Back");
// 在模型中保存 MenuState<2>，两层包含根层。
// 在有确定可用高度的容器里调用 ui.show(MENU.component(&model.menu, theme))。
```

| 应用入口 | 接入方式 |
|---|---|
| 布局 | 设置 `App::ADAPTIVE_LAYOUT = true`，在 `resolve_layout` 中转发给 `MENU.resolve_layout`，在 `layout_committed` 中调用状态的同名方法。菜单按容器分到的宽度、当前字体行高和主题间距选择单双栏。在候选布局内完成切换后才提交一帧。 |
| 动作与返回 | 在 `update` 中交给 `MENU.handle`。收到 `MenuOutcome::Action(command)` 时更新业务模型。在 `local_back` 中用 `MENU.can_back` 检查当前焦点，只有它能返回时才向 `MENU.back_key()` 发送 `Dismiss`。引擎先处理编辑和模态框。 |
| 滚动 | 将 `on_scroll` 的键和像素偏移转发给 `MENU.scroll`。父层保存可见条目锚点与行内偏移，返回时可恢复原位置。 |
| 外观与动效 | 将局部主题传给组件和布局解析，使用 `WidgetClass::MENU_ITEM` 和 `MENU_BACK` 定制部件。需要层级切换动画时，启用 `menu-motion` 特性，并在 `App::animations` 中调用 `model.menu.bind_animation(MENU.key, bind)`。动画使用主题的页面转场，支持 `MENU.motion` 局部覆盖和减少动态效果。 |

`MenuPresentation` 可选 `Auto`、`SinglePane` 或 `SplitPane`，`pane_width` 可覆盖自动模式的最小栏宽。双栏展示上一级和当前层，可以直接点上一级的同级分支。根层只有一栏。

`Menu<Command, ITEMS, HEIGHT, MIN_ROW>` 的容量参数分别表示每层条目业务上限、规划用最大视口高度和最小行高。默认 HEIGHT 覆盖 u16 能表示的视口，MIN_ROW 为 16 像素。使用 `capacity_full_for` 传入产品视口后，规划器按实际高度、声明的 HEIGHT 上限和可见行两侧的预取行推导节点与文字池容量。菜单从模型中遍历各层，按可同时挂载的窗口计算标题、值、分隔符和返回文案的 UTF-8 字节。产品会在运行时下载新菜单，或初始视图只有一个空的可选菜单时，可以为该组件声明同时挂载的文本总预算，例如 `with_text_budget::<2048, _>(menu.component(&state, theme))`。宿主检查规划时提供的数据，运行时在提交帧前检查实际窗口的字节数。菜单键及各条目派生的键须与同场景的其他控件错开。使用 `item_key(id)` 可在检查器中定位真实行按钮。

完整的公开接口消费者见 SDK 控件包中的 `tests/menu.rs`。Widget Demo 的「布局 → 选单」提供两份 `liuli-trace 1` 夹具，分别为 `replays/portrait-menu.trace` 和 `replays/landscape-menu.trace`。

#### 跨屏菜单页面

共享菜单在 `apps/menu-demo` 中用一个普通 `page!` 声明列、标题行、亮度、菜单占位和帮助文字。菜单项和预设值存放在只读表中。彩屏宿主提供语言、亮度和当前主题，OLED 使用板包配置的按钮和两块帧缓冲。两个宿主使用相同的标题和进度绑定。菜单占位、标题字体和默认间距仍通过流式布局适配器解析。

单色页式屏幕可组合 `mono` 和 `flow-motion`。`PageState` 持有一份有界几何表，按键与旋钮经 `Menu::input` 驱动各菜单的独立导航状态。页状态中的几何容量取 `PAGE.node_count()`，进度动效轨道数取 `PAGE.count(NodeKind::ProgressBar)`。末尾的 MENUS 泛型是菜单槽上限，默认为一，可用 `PAGE.count(NodeKind::Custom)` 按声明预留。纯状态页可把菜单层数和槽数都设为零，用 `draw_content` 绘制。多菜单页按声明顺序传给 `draw_menus`，局部更新时将模型的变更字段掩码交给 `draw_outputs`，页面声明负责定位标题、进度条和可见菜单行。`needs_frame()` 表示当前有失效内容或未完成的运动。外部数据变化时调用 `invalidate_values()`，下次绘制将按文本和可用空间重新排版。[参考板及占用测量](nucleo-u545re-q.md)

### 控件布局与部件样式

控件通过 `NodeProps` 声明所需宽高，父容器分配空间，命中和焦点使用排版后的控件边界。需要单独限制页签时，在声明页签栏后用稳定键调用 `set_layout_constraints(key, min_w, max_w, min_h, max_h)`。例如将宽度的上下限均设为 `Some(80)`，就能让该页签在有足够空间时保持 80 像素宽。外边距参与排版，`set_offset` 在排版结果上移动控件及其命中区域。

Tabs 把栏底线映射到轨道部件，把选中标记映射到指示器部件。默认外观为整栏宽的 3 像素下划线。下面的主题让标记跟随文字和图标的实际宽度，切页时平移，距底边 2 像素。

```rust
use liuli::prelude::*;
use liuli_widgets::Theme;

const TABS: Parts<Tab> = Tab::parts().indicator(PartStyle::new()
    .layout(IndicatorLayout {span: IndicatorSpan::Content, edge_offset: 2, ..IndicatorLayout::UNDERLINE})
    .radius(2).motion(IndicatorMotion::Slide));
let theme = Theme { parts: Theme::DARK.parts.merge(TABS), ..Theme::DARK };
```

`IndicatorShape` 提供底线、顶线、填充和隐藏。`track(PartStyle::new().thickness(0))` 单独隐藏分隔线。`IndicatorMotion` 提供居中展开、淡变、平移和即时切换，持续时间和缓动取自主题的选中态动效。平移由页签栏统一绘制，换行和滚动使用同一组逻辑坐标。减少动态效果时直接呈现最终状态。

**主题与实例的覆盖顺序。** 控件类别默认值先应用，同一主题中匹配该 `WidgetClass` 的规则按声明顺序合并，最后合并页面 `parts:` 中声明的 `Parts<控件>`，或通过 `Children::style_parts(key, parts)` 设置的实例样式。每次合并只覆盖显式提供的属性。`with_rules` 安装整张规则表。对子树使用派生的主题，对某个实例使用按键覆盖。文本、指示器和焦点环分别取色。

**第三方控件。** 控件包可以定义 `const METER: WidgetClass = WidgetClass("vendor.meter");`。声明自绘节点时使用 `NodeProps::new().with_parts(theme.parts.resolve(METER))`。在 `App::measure_custom` 中通过第 5 个参数 `metrics: PartMetrics` 读取固有尺寸（默认实现可忽略 `_metrics`），在 `paint_custom` 中通过 `canvas.parts()`、`foreground()`、`background()` 和 `selection_indicator(control, content)` 读取相同样式和状态。颜色和指示器几何变动只需重绘，参与自绘测量的部件尺寸变动会触发重新测量。

每个场景默认最多保存 12 份不同的非空部件样式（可通过 `LIULI_MAX_PART_STYLES` 配置 `0..=254`），相同样式由多个节点共用。容量耗尽通过 `BuildError::PartStyles` 报告。诊断代码通过 `RetainedTree::part_style(key)` 读取合并结果，替代直接访问底层 `part_styles.get(slot)`。使用桌面检查器点选页签，也能查看指示器几何、颜色、过渡和分隔线厚度。

### 控件状态动画与主题

控件声明时用 `theme.motion.state(state, local)` 解析当前作用域的规则，再用 `NodeProps::state_motion` 绑定状态。支持 `Pressed`、`Checked`、`Focused`（可见焦点）和 `Value`（按 min/max 归一化）。框架在提交成功后保存上一次目标。按稳定键复用的控件可以在动画中途反向。逻辑状态和操作立即生效，自绘时读取 `canvas.state.anim_progress`，范围为 0 至 1000。内置按钮、开关、复选框、单选项、滑块和进度条共用这条路径，拖动滑块时手柄直接跟随触点。

下面是包外控件声明一条局部规则所需的代码。已有的 `ThemedUi` 会把页面或父组件的主题传给子组件。

~~~rust
let motion = ui.theme().motion;
let local = StateMotion::new(MotionState::Checked, 480, Easing::Linear);
let props = ui.theme().control()
    .checked(selected)
    .clickable(true)
    .focusable(true)
    .state_motion(motion.state(MotionState::Checked, Some(local)));
ui.raw().custom(key, props)?;
~~~


- 可在主题上使用 `Motion::STANDARD`、`SNAPPY` 或 `REDUCED`，也可用 `ThemedUi::with_style` 为一组控件覆盖 `Style.motion`。根主题启用 `with_reduced(true)` 后，子作用域继承该偏好。当前控件在下次提交抵达终态，仍会显示选中、按下和焦点反馈。
- 控件可选内置缓动，或用 `StateMotion::with_curve` / `Motion::with_state_curve` 引用静态 `StyleCurve`。可自定义三次贝塞尔控制点或提供 17 个等间距采样值。[页面 DSL](manual/features/page-dsl.md) 还可分别声明状态进入、退出的时序。每棵树共用 `MAX_ANIMATIONS` 个时序槽，自定义曲线及非统一时序配置占用该配额；相同配置可复用，超限返回 `BuildError::MotionCurves`。所有通道使用同一内置缓动和时长时不占槽。
- 页面、入场、退场使用 `Motion.page`、`entrance`、`exit`。调用 `PageTransition::play_styled(motion, role, local, now)` 解析预设、时长和曲线。退场自动倒放，节点需保留到结束。应用持有的转场在偏好改变时调用 `apply_motion(motion, now)`，即可在同一事务抵达对应的终帧。业务采样周期和提示停留时间由应用独立设置。

### 模型持有的动画

单个数值变化用 `Tween`，自绘控件可以把它的值解释为角度、颜色混合比例或仪表读数。整页或子树的常用动效用 `PageTransition`。两者都存入应用模型，在 `App::animations` 绑定到稳定键，由宿主原有的 `Engine::tick` 和 `wakeup` 驱动。例如，可以把一张卡片绑定到 `Key(42)`：

```rust
// App::animations
fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
    bind(Key(42), &mut m.card);
}

// 在 update 中播放并返回 Change::View
m.card.start(TransitionKind::FloatUp, now, 280);

// 在 view 中声明并装饰卡片后
m.card.frame().apply(ui, Key(42))?;
```

引擎合并下一帧、业务定时器和按键重复的唤醒时间。动画延迟期间可以休眠，迟到的帧按单调时钟直接追到当前进度，最后一帧提交后停止唤醒。注册时也应列出属于其他页面的动画，框架会在节点退出已提交的树后取消它们。旧应用可以继续使用手工采样接口。迁移时删除对应的 `on_timer` 和 `next_deadline` 分支，在视图中读取 `Tween::current()` 或 `PageTransition::frame()`。重新调用 `animate_to` 会从事件发生时的取值续接，`cancel(now)` 会冻结当时的值。

| 需求 | 用法 |
|---|---|
| 内置动效 | `TransitionKind::ALL` 包含四向滑入、四向浮入并淡显、淡显、放大进入、缩小进入、弹出、脉冲、摇动、弹跳和翻转。 |
| 缓动 | `Easing::ALL` 列出 12 条曲线，包括线性、二次和三次缓入缓出、SmoothStep、SmootherStep、回弹超调、落地回跳和末端阶跃。`Curve::Bezier(CubicBezier::new(250,100,250,1000).unwrap())` 按时间轴求值。`Curve::Custom(fn(u16) -> i16)` 接受千分比时间，允许中间值超调。 |
| 延迟、倒放、重复、往返 | 用 `Timing { delay_ms, reverse, repeat, alternate, ..Timing::once(ms) }` 和 `PageTransition::play`。`Repeat::Times(n)` 计单程次数，往返一轮取 2。播放退出动效时，需保留节点到终帧，再由应用执行路由切换。 |
| 多段与并行动画 | 给 `Playback` 绑定节点，在视图中用同一个 `progress()` 采样多组 `Keyframes`。每组由调用方提供有序切片，首尾时间为 0 和 1000；每个键控制到下一个键的插值曲线。相邻键取相同值可让某个属性等待其他属性完成。 |
| 自定义转场 | `PageTransition::with_curve` 改变时间曲线，`play_custom` 接受从缓动进度到 `TransitionFrame` 的函数。也可以直接根据模型构造帧，或在自绘控件中驱动其他属性。 |

`TransitionFrame.layout` 的位移按父容器内容框的宽高计算，`grow` 围绕子节点中心改变布局框，子节点的绘制与命中随框移动。文字仍用原来的字号。增强档可叠加 4 位组透明度和绕 Y 轴的投影。基础档的淡显与翻转预设以尺寸变化表达，浮入保留位移。关键帧切片可以放在 Flash，播放和调度均无需堆分配。

### 主题系统与按能力细粒度配置

主题由正交、可独立替换和逐项微调的配置令牌组成：`ColorScheme`（画布、三级抬升表面、`border_strong`、主文字/次文字/禁用文字、`accent`、`danger`、`success`、`warning`、`focus`）、`Density`（控件高度、间距、内边距、标题/图元高度）、`Shape`（三档圆角与边框线宽）、`Typography`（标题/正文/说明字体槽）、`ElevationScale`（`Raised`/`Floating` 阴影偏移、模糊、透明度与色调抬升）、`GlassStyle`（毛玻璃模糊半径、透色遮罩颜色与透明度、高光边框）、`InteractionStyle`（`FocusRingStyle` 启用/线宽/外扩/圆角模式、`PressFeedback` 暗化/提亮/强调染色/禁用、模态遮罩透明度）、`Motion`（状态时长与曲线、页面/入场/退场样式、减少动态效果偏好、按压深度与提示停留时长）以及 `EffectsConfig`。

- 预设构造：`Theme::DARK`、`Theme::LIGHT` 与 `Theme::preset(ThemePreset::{Liuli, Classic, Industrial}, dark)`；`EffectTier::{Flat, Depth, Tinted, Glass}` 作为构造 `EffectsConfig` 的快捷挡位。
- 逐项独立覆盖：所有结构字段和单能力开关都可以单独调整，例如 `theme.with_shadows(false)`、`theme.with_press_depth(false)`、`theme.with_glass_blur(false)`、`theme.with_blur_radius(3)`、`theme.with_glass_tint(None, 8)`、`theme.with_rounded_focus(true)`、`theme.with_control_height(38)`、`theme.with_motion(Motion::SNAPPY)`，也保留 1.x `Theme::with(Style { .. })` 的局部覆盖兼容。
- 语义化容器与按钮变体：`SurfaceSpec` 统一组合 `Material::{Solid, Glass { .. }, Transparent}`、`Elevation::{Flat, Raised, Floating}` 与 `Compositor`（组透明度与 3D 投影）；`ButtonVariant` 提供 `Surface`、`Primary`、`Secondary`、`Outline`、`Ghost`、`Danger`。通过 `ThemedUi` 作用域构建器声明 `card` / `surface_column` / `button` 时，框架按 `EffectsConfig` 自动降级（例如关闭模糊但保留透色玻璃，或无图层后端时退回实色抬升卡片），同时保持 `Compositor` 变更可命中 `reuse_groups` 缓存。

焦点框默认跟随控件的 `radius`。例如按钮半径为 6 px、四周留有空间时，默认焦点框外扩 2 px，外侧半径为 8 px，描边宽 2 px。靠近裁剪边界时，圆角框会等量缩小四边的外扩距离。直角按钮使用直角框；主题或局部作用域可用 `with_rounded_focus(false)` 强制使用直角框。键盘或旋钮导航显示焦点框，触摸按下控件会隐藏它。

## 表面效果与图层合成

在父容器的构建闭包中先声明控件，再用同一个稳定键调用 `decorate`（或直接使用 `ThemedUi::surface_column` / `card`）。基础档和增强档都可以使用 `theme.elevation(Elevation::Raised)`。也可直接传入 `Shadow` 与 `PressDepth`（如 `PressDepth::OFF` 或 `PressDepth::custom(ms, scale, easing)`）独立控制阴影偏移、模糊宽度、0 到 15 的透明度和按压收缩曲线。阴影服从父级裁剪，保留原来的布局、点击区域和绘制顺序。

增强配置下，`Layer` 支持 `backdrop_radius`（0 到 24）、`tint_color` 与 `tint_alpha`（0 到 15，为透明毛玻璃提供可读的磨砂透色层）、组 `opacity` 与 `Projection` 3D 透视。下例用 `ThemedUi` 与 `SurfaceSpec` 让玻璃卡片随能力配置自适应，完整交互调参见 Widget Demo 的 `src/depth.rs`。

```rust
use liuli::prelude::*;
use liuli_widgets::{ButtonVariant, Compositor, Elevation, Material, SurfaceSpec, Theme, ThemedUi};

fn card(ui: &mut Children<'_, '_>, theme: Theme) -> Result<(), BuildError> {
    let mut tui = ThemedUi::new(ui, theme);
    let spec = SurfaceSpec::CARD
        .with_material(Material::glass(5, 7))
        .with_elevation(Elevation::Raised)
        .with_compositor(Compositor::isolated(12, Projection(32)));
    tui.card(Key(30), spec, |body| {
        body.button(Key(31), "Open", IconKind::None, ButtonVariant::Primary)
    })
}
```

Projection 用 256 个单位表示一整圈，围绕卡片的竖直中心轴投影到布局框中。64 和 192 正好侧对屏幕，此时卡片的画面和触摸区域均为空。背面按物理翻转镜像显示。Demo 在越过侧面时切换背面内容和朝向，保持文字可读。引擎用同一逆映射进行绘制、点选和点击命中。用 Tween 更新角度或整组透明度即可制作转场。

每棵树默认可装饰 8 个稳定键（可通过 `LIULI_MAX_EFFECTS` 配置）。基础档按全局像素坐标直接绘制阴影。增强档先在局部矩形里绘制整棵子树，再合成一次。透明区域保留背景，文字和按钮重叠处具有一致的组透明度。毛玻璃使用半径 0 到 24 的可分离盒式滤波，从先前绘制的背景读取包含边缘邻域的像素。移动或移除表面时会更新旧、新覆盖区域。受裁剪的表面在自身可见区域内采样，并受父级裁剪约束。

增强档默认给每份命令列表 512 KiB 像素预算，两份命令列表用于事务提交。单个图层每个可见像素占 2.5 字节（RGB565 色彩与 2 像素共 1 字节的打包 A4 透明度），启用毛玻璃时还需为含采样边缘的背景区域预留每像素 2 字节（原地盒式模糊与预烘焙透色遮罩，无额外 scratch 缓冲）。可通过 `Engine::set_layer_budget(bytes)` 调整单份预算。超出预算会返回 `BuildError::LayerPixels`，从 `build_failure` 可取得控件键。上一帧继续有效，修正后可通过 `commit_view` 重试。检查器的帧报告列出活动列表的 `layer_pixel_bytes` 和本帧跨帧复用的子树数量 `reused_groups`。

## 控件主体、焦点与命中

触摸设备和通用模拟器默认使用 `InitialFocusRing::OnNavigation`。首帧会选好逻辑焦点，当前页签仍显示选中指示器。首次键盘导航、旋钮步进或确认时显示焦点框，手指按下时隐藏，点空白处也生效。弹窗关闭后会恢复触发控件的焦点，并沿用最近的输入方式。

纯按键产品需要开机提示操作目标时，可以在构建首帧之前选用 `InitialFocusRing::Visible`。板端使用 `Engine::new_in_place_with_focus(storage, model, fonts, screen, now, InitialFocusRing::Visible)`。桌面使用 `AppSession::with_options`，传入 `SessionOptions { initial_focus: InitialFocusRing::Visible, ..Default::default() }`。运行中仍可通过 `try_set_focus_ring_visible` 调整提示。旧版 `.events` 回放显式选择可见策略，以复现已有首帧金图。

在 `NodeProps::geometry` 声明一份静态 `WidgetGeometry`，内置控件、第三方控件和检查器可使用同一份解析结果。主体支持跟随主题圆角的 `Surface`、直角矩形、指定圆角、居中圆盘、胶囊和带填充规则的静态路径。形状随实际布局尺寸解析。例如宽 80、高 40 的圆形按钮在中间占用 40×40 像素，布局仍占 80×40。普通形状可以共享 Flash 中的声明，使用它们的节点无需占用表面效果槽。

```rust
use liuli::prelude::*;

const CHIP: WidgetGeometry = WidgetGeometry::new(Outline::Capsule);
let props = NodeProps {
    width: Length::Px(80),
    height: Length::Px(32),
    focusable: true,
    focus_ring: FocusRingStyle::DEFAULT.with_gap(2),
    ..NodeProps::new().geometry(&CHIP)
};
```

默认焦点围住主体，触摸命中整个布局框。设 `hit: HitArea::Outline` 则按填充后的形状命中，孔洞允许点选后面的元素。旋钮使用完整圆盘，滑块使用手柄可扫过的区域，页签的键盘焦点与当前页指示器各自独立。组合控件可以通过 `FocusTarget::Part(&FocusPart { part, bounds, outline })` 指定部位、边界及轮廓。边界可以取内边距、每轴 0 到 1024 的相对区域，或随主题手柄尺寸变化的滑动范围。自绘回调可从 `canvas.body_outline()` 取主体边界，也可用 `RetainedTree::focus_outline(key)` 检查实际焦点目标与绘制范围。在桌面预览中按住 Shift 点选控件，检查器会列出焦点形状、部位、主体边界、实际外扩量、线宽和命中策略。

`FocusRingStyle::offset` 沿用外沿相对主体的距离；`with_gap` 表达主体到描边内沿的间隙。线宽为 1–3 个逻辑像素，线宽加间隙最多 7 像素。空间不足时统一收紧外扩量。路径外环在布局后的像素坐标中按填充区域作圆盘膨胀或腐蚀，使用 2×2 子像素采样；凹角、孔洞和非等比拉伸遵循同一规则。焦点环只参与绘制，旧、新绘制范围一起失效。未声明几何的控件继续使用原 `radius`、`FocusRingStyle` 和 `SurfaceComposition::outline`。显式圆盘、胶囊或路径优先于旧表面轮廓，`Outline::Surface` 会继承旧表面配置。命中默认继承 `SurfaceComposition::hit_outline`，也可以显式指定 `Bounds` 或 `Outline`。原先直接读取底层 `StoredProps::static_text` 或 `dyn_text` 的代码请改用 `StoredProps::text()`，按返回的 `TextRef` 区分静态和动态文字。直接构造底层 `PaintCmd::MaskGroup` 的后端需传入节点的 `slot`，以便通过 `SceneResources::geometry(slot)` 解析遮罩轮廓。自定义命令解释器还需处理路径焦点环、大圆角及其阴影。

## 路径、轮廓与子树遮罩

自绘控件使用 `PreparedPath<N>::prepare(verbs, steps)` 定义路径。坐标范围是每轴 0 到 1024，绘制时映射到控件给出的局部矩形。路径支持多段轮廓、直线、二次和三次贝塞尔曲线。填充可选非零环绕或奇偶规则，绘制开放路径时仅填充会自动闭合。描边宽度使用路径坐标单位，端点和接合处为圆形，图元输出裁在目标矩形内。曲线在准备阶段按每段 `steps` 细分，可按最大显示尺寸选择精度；边数超过 `N` 返回 `BuildError::PathEdges`。

固定图形可以在编译期准备，用 `WidgetCanvas::static_path` 提交一次绘制命令。动态路径使用 `WidgetCanvas::path`，引擎将边复制到有界命令表，每四条边占一个槽位，另需一个头部槽位。命令容量不足返回 `BuildError::Commands`。路径填充与描边使用每像素 2×2 覆盖采样。

主题表面通过 `SurfaceSpec::with_composition` 设置轮廓、子树裁剪、透明度遮罩与阴影来源。作用域内的 `Children::decorate` 和第三方控件可以传入同一份 `SurfaceComposition`。例如，带外阴影的卡片可以让内容沿主题圆角裁剪，并在底部 40 像素逐渐透明：

```rust
use liuli::prelude::*;
use liuli_widgets::SurfaceSpec;

const CARD: SurfaceComposition = SurfaceComposition {
    clip_content: true,
    mask: Mask::FadeBottom(40),
    ..SurfaceComposition::DEFAULT
};

let spec = SurfaceSpec::FLOATING.with_composition(&CARD);
```

`Outline::Surface` 读取控件解析后的圆角，`Outline::Path` 可复用填充用的静态路径和填充规则。开启 `hit_outline` 后，轮廓的孔洞也会从点选区域中扣除；默认保留矩形触摸目标。`Mask::Alpha` 可以引用静态 L565 位图的透明度，例如 A4 蒙版。遮罩作用于整组绘制完成的子树，重叠的子控件共同渐隐。基础档按每行 16 像素使用有界临时缓冲，支持嵌套裁剪和遮罩。

两档都支持 `ShadowSource::Outline`，从表面轮廓投影。增强档还支持 `ShadowSource::Content`，从合成后的子树透明度投影，适用于有透明孔洞的图标或图片。为基础档声明带内容投影的阴影会返回 `BuildError::UnsupportedEffect`。阴影可以延伸出布局框，最终输出仍受父级可见区域约束。引擎在表面移动或移除时同时考虑旧、新阴影范围。

## 字库与图片

单色屏应用可在 `liuli` 依赖中启用 `features = ["misc-fixed"]`，使用原生单色点阵的可打印 ASCII 字库。下面的配置用 6×10 Medium 作正文，8×13 Bold 作标题。标题控件通过 `.font(FontId::Title20)` 选择标题槽位，实际尺寸由槽位绑定的字型决定。[U545 实板示例](nucleo-u545re-q.md)

~~~rust
use liuli::prelude::FontSet;
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};

let fonts = FontSet::single(medium_6x10()).with_title(bold_8x13());
~~~

device-ui/assets/fonts.toml 中的 source、charset 和 output 都相对配置文件。每个 [[font]] 提供源字体、Unicode 字符集文件、字号和一个源字体具备的回退字符。budget 限制所有槽位生成的总字节数。把纯数字项目的 fallback 设置为项目中已有的字符即可；配置文件支持多项和自定义像素字号。

~~~sh
tools/bin/liuli-fontpack pack --project device-ui/assets/fonts.toml
tools/bin/liuli-fontpack verify --project device-ui/assets/fonts.toml
tools/bin/liuli-image logo.ppm device-ui/assets/logo.l565
~~~

图片工具接收 PNG、PAM 和二进制 RGB8 PPM（P6）输入，支持 `--v2`、`--rle`、`--alpha4`、`--mask-a4`、`--indexed4`、`--indexed8`、`--dither` 与 `--chroma-key`。在应用里用 Bitmap::from_asset(include_bytes!("../assets/logo.l565")) 建立静态图片，在 paint_custom 里向 canvas.bitmap 传入目标矩形、旋转角和 0 到 15 的透明度（开启 `bitmap-pivot` 时可用 `BitmapView::around_pivot` 绕轴心旋转）。一个整圈是 256 个角度单位。样例使用的字体子集随附 OFL 许可证；替换字体时保留新字体的再分发许可。

基础档可用 Lf4Font::from_bytes 和 FontSet::single 直接读取 LF4 v1 与 v2 字库。增强参考板把索引映射到地址空间，传给 Engine::present_with_font 的 FontProvider 仅在字形与条带相交时读取位图。StoredFont、ReadAt、Cached 分离索引验证、按偏移读、缓存预算和调用方提供的字形缓冲区。未找到的字符、格式错误和底层读取错误分别返回。多种字体槽使用不同资源时，读取实现需按 FontId 分派。

## 增强档文本框

用下面的命令打开单行编辑器。输入控件取得框架焦点后，预览器会显示“输入到当前文本框”。在此处使用系统输入法、粘贴文本或用左右方向键和退格键编辑。用 --headless 可重放组合更新、提交和取消，逐帧检查增量绘制与全屏参考图像。

~~~
python tools/build-ui.py --offline --app liuli-alarms/Cargo.toml --action run --plan-example editor --app-features enhanced -- --example editor -- liuli-alarms/examples/fonts/Arabic.ttf liuli-alarms/examples/fonts/Devanagari.ttf
~~~

示例把 TextField 放在模型中，用 accepts_text 和 update_text 接收焦点路由的 TextInput。预编辑与已提交字符串分开保存，按字素进行删除，按视觉顺序移动光标。paint_model 提交不可变的 RGB565 文本图，保留到该帧被替换。单行控件在创建时指定最大 UTF-8 字节数，容量或栅格化失败时保留上次成功的文字和图像。

若文本控件需要直接把借用的输入写入模型，可实现 `App::update_text`。Widget Demo 的「输入 → 滚轮编辑」页将提交、移动光标和退格交给 `MultiLineState::apply_text`，省去了消息中的字符串副本。

## 录制、排查与回归

在浏览器里 Shift + 点击节点可查看键、祖先、声明尺寸、测量结果、裁剪与最终颜色，同时可对照实际输入目标。Theme::control 记录主题、声明位置以及每个局部覆盖的来源，检查器展示当前已提交视图的记录。帧诊断记录触发输入和命中路径、实际变色像素、传输字节、内嵌字形请求次数和字节数、跨条带重复请求及容量峰值。状态面板显示焦点、捕获者、节点数、命令数、文本池字节数和本帧传输像素。Damage 和 Bands 标注重绘与发送区域。点击“导出操作回放”，将文件放入应用的测试夹具目录。以下命令在从初始模型启动的模板上重放，包括计时器推进及触点 ID：

~~~
python tools/build-ui.py --offline --app device-ui/Cargo.toml --action run -- --example preview -- --replay recorded.trace
~~~

对告警应用，先给 preview 传入字库路径，再传 --replay 与文件路径。回放逐帧比较增量渲染与全屏重绘；用模型、焦点或截图断言额外验证业务结果。每次预览保留最近 16 帧的 PNG，完整事件记录最多 8 MiB，达到上限会明确报错。

在 SDK 根目录运行以下诊断和编辑器回放。两条命令都使用随包资源。

~~~sh
python tools/build-ui.py --offline --app liuli-alarms/Cargo.toml --action run --plan-example diagnostics -- --example diagnostics
python tools/build-ui.py --offline --app liuli-alarms/Cargo.toml --action run --plan-example editor --app-features enhanced -- --example editor -- --replay docs/hardware/rc1-browser-ime.trace
~~~

诊断示例在同一个 96 × 48 场景内重现三类故障。点 (8, 8) 应当选中按钮 11，命中报告给出挡住按钮的可点击标签 12。将覆盖层的 clickable 设为 false 即可让点击落到按钮。第二帧只修改根节点的 theme_id，报告显示像素变化为零，仍传输了 9,216 B；移除没有视觉变化的版本递增可避免这次整屏发送。最后一次更新超出列表的八条业务上限，错误列出页面 7、键 100 和 ItemLimit。例子断言上一帧仍然可用，再通过 AppSession::recover 缩小活动窗口并提交视图。

## 从 v0.2 迁移与恢复

两个原有应用、LF4 v1/v2、L565 v1/v2 和旧 .events 回放均保留原入口。新应用使用 AppSession::<YourApp>::new 设置模型、FontSet 和显示尺寸。设备使用 Engine::new_in_place_with_fonts，在单调毫秒时钟下依次调用 tick（或 try_advance）、handle_input（或 try_dispatch）和 present。

## 硬件移植（统一接口）

所有硬件胶水类型统一通过 `use liuli::prelude::*;` 导出，按能力解耦、与底层总线协议（SPI / QSPI / 8080 / RGB-LTDC）无关：

| 抽象能力 | 核心接口 | 适用场景与说明 |
|---|---|---|
| 同步显示输出 | `DisplaySink`（`flush_rect(&mut self, rect, pixels: &[u16])` + `finish_frame()`） | 引擎直接递交整块连续 `&[u16]` 条带像素，无需经由 `DrawTarget` 逐像素迭代器转换；适用于 SPI、QSPI、8080 并口或 SDRAM/LTDC 双缓冲。已有 `DrawTarget<Color = Rgb565>` 可用 `EgDisplaySink` 包装，字节窗口总线可用 `ByteWindowBus` + `ByteWindowSink`（1.x 仍兼容 `SpiWindowBus`、`SpiWindowTarget` 与 `present_sync*`）。 |
| 异步双缓冲 DMA | `DmaSink` + `DmaCoordinator` | 使用 `FreeBand -> ReadyBand -> InFlightBand` 编译期所有权流转；通过 `DmaCoordinator::with_wire_order(ByteOrder::BigEndian)` 或 `encode_rgb565_words` 完成字节序转换，`Engine::poll_dma`（或 `poll_dma_with_provider`）驱动零拷贝流水线。 |
| 多指触摸追踪 | `TouchTracker<N>` + `TouchPoint` | 仅向 `tracker.update(&contacts[..count], \|ev\| ...)` 或 `cancel_all` 传入当前采样到的触点数组，框架自动差分生成顺序正确的 `PointerUp` / `PointerMove` / `PointerDown` / `PointerCancel`。 |
| 32 位环形时钟 | `MonotonicClock32` | 通过 `MonotonicClock32::new(ticks_per_ms)` 或 `from_hz(hz)` 将 32 位溢出计数器转换为无回退的 `InstantMs`。 |
| 非 XIP 外置字库 | `ReadAt` + `BlockCache` + `StreamingFont` / `HybridFontSet` | 与片内 `FontSet` 统一接入 `Engine::present` 与 `Engine::poll_dma_with_provider`，按需流式读取 Flash/SD 字体。 |

设备主循环典型写法（同步输出路径）：

```rust
let mut tracker = TouchTracker::<5>::new();
let mut clock = MonotonicClock32::from_hz(CPU_HZ);
loop {
    let now = clock.sample(read_hw_counter());
    engine.tick(now)?;
    match touch.poll_contacts(&mut points) {
        Ok(n) => tracker.try_update(&points[..n], |ev| engine.handle_input(ev, now).map(|_| ()))?,
        Err(_) => tracker.try_cancel_all(|ev| engine.handle_input(ev, now).map(|_| ()))?,
    }
    engine.present(&mut display_sink, &mut scratch)?;
    sleep_until(engine.wakeup(clock.now()));
}
```

try_message、try_dispatch 和 try_advance 提供事务结果。Busy 会交还尚待处理的消息或输入，在 DMA 完成后重试。WentBackwards 要求宿主修正时间。Build 表示提交失败，活动树和之前完成的帧仍可使用；模型可能已更新。读取 build_failure，按其中的页面、可用的控件键和资源类别修正模型，再调用 commit_view。重复业务消息可能重复执行它的副作用。AppSession::recover 可在桌面执行同样的修复和像素校验。

启用 `input-trace` 的宿主可用 `Engine::try_dispatch_with_receipt` 获取原始输入的录制标记。即使绘制失败，引擎仍会标记已经通知应用或保留了交互状态的输入。

导航示例在 liuli-alarms/src/lib.rs。Navigator 以 const 容量保存携带参数的页面枚举。确认框关闭后才处理页面返回。离开列表前保存条目键、偏移和焦点，返回时通过 page_restore 提供这些值。运行 workflow 测试可检查整条路径。

一页有多个滚动容器时，通过 `page_restore(model, page).scroll_key` 指定要随页保存和恢复的容器。方向键将焦点移入嵌套视口时，发生移动的每一层都会触发一次 `on_scroll`，本次输入的模型更新合并为一次视图提交。


## 容量档位与声明式布局进阶

### 1. 从视图生成编译期容量

应用返回 `impl Scene`。构建工具从实际场景推导节点数、嵌套深度和文字槽，生成固件的静态数组。条件面板、延迟挂载的页签和业务列表都能声明峰值。绘制命令、图片字节、动画池等预算可以独立设置。条带、引擎实例、业务模型和栈单独计量。[容量接口和构建示例](capacity.md)

### 2. 链式 `NodeProps`、网格、横向滚动与 2D 焦点
- **`const fn` 构建器**：`NodeProps::new().width(...).height(...).padding(...).gap(...).justify(Justify::SpaceBetween).grid_cols(cols).bg(...).fg(...).accent(...).border(color, w).radius(r).focusable(true).clickable(true)`。
- **扩展容器与排版**：`Justify::{Start, Center, End, SpaceBetween, SpaceAround, SpaceEvenly}` 控制主轴分配；`Children::grid(key, cols, props, ...)` 构建固定列数网格；`Children::scroll_x(key, props, ...)` 支持横向滚动容器。
- **2D 方向导航与物理滚动**：`NavDir` 在树中执行几何方向焦点移动；`ScrollPhysics` 提供 Q8 定点滑动惯性、阻力衰减、越界回弹（`with_bounce`）和刻度吸附（`with_snap`）。

`scroll_x`、`scroll_y` 和可横滚的 Tabs 默认支持跟手拖动与抬手惯性。引擎在拖动超过阈值时按方向选择一个视口，从带单调时间的输入估算速度。停住手指后再松开会消除旧速度，新的触摸可以截停滑行。按键或旋钮移动焦点时，布局优先保证焦点可见。

容器可以用 `NodeProps::scroll_policy(ScrollPolicy::snap(158))` 按 158 像素间隔吸附，也可以用 `ScrollPolicy::DIRECT` 仅跟手滚动。主题化容器和 Tabs 继承减少动态效果偏好。自定义控件可用 `theme.scroll_policy(local)` 解析同一偏好。配置吸附的容器在减少动态效果时直接对齐最近的停靠点。虚拟列表通过 `App::on_scroll` 接收拖动和滑行的偏移，按需构建可见行；`VirtualList::policy` 支持局部策略。

需要按钮控制时，通过 `App::scroll_controller` 按容器键返回一个模型中的 `ScrollPhysics`。按钮可调用 `scroll_by_stop(1, now, true)` 前往下一项，或用 `scroll_to(offset, now, true)` 前往指定内容坐标。引擎提供测量边界、输入、动画时钟和唤醒调度。旧应用可移除这个控制器在 `App::animations` 或应用定时器中的重复注册。

### 3. 扩展控件、表单、图表与转场
`liuli_widgets` 提供高阶组件，全部保持 `#![no_std]` 与有界内存：
- **表单与数值日时**（`inputs`、`numeric`、`datetime`、`date_field`）：`Checkbox` / `paint_checkbox`、`radio` / `paint_radio`、`Dropdown`（`DropdownState`）、`roller`（`RollerState`）、多行文本编辑器 `multi_line_editor` / `paint_multi_line_editor`（`MultiLineState`）、`SpinBox`、`PinInput`、`Ipv4Input`、`HexInput`、`RangeSlider`、`color_temp_slider`、`slider_readout`、`DatePicker`、`Calendar`、`TimePicker`、`DurationPicker`、`WeekdayRepeat` 与 `date_field::DateField`。
- **数据展示与仪表**（`data`、`charts`、`radial`）：`data_table`、`SelectableTable`（`output-routing`）、`Gauge` / `paint_gauge`（`GaugeDial`）、`spinner`、`radial::{RadialScale, DialFace}`、`RichText` / `paint_rich_text`（`TextSpan`）、`Marquee`、`QrCode`、`CartesianChart` 以及 `paint_area_chart` / `paint_bar_chart` / `paint_stacked_bar_chart` / `paint_horizontal_bar_chart` / `paint_multi_line_chart` / `paint_donut_chart` / `paint_waveform` / `paint_status_grid` / `paint_telemetry_chart`（`ChartSeries`）。
- **HMI 与弹层**（`hmi`、`overlays`）：`FormRow`、`accordion_header`、`TreeRow`、`wizard_steps`、`banner`、`empty_state`、`softkey_bar`、`BottomSheet`、`NavigationDrawer` 与 `AnchoredPopover`。
- **页面转场**：单页预设与自定义动效使用 `PageTransition` 和 `TransitionFrame`；启用 `page-transitions`（已包含在 `design-system` 中）后，使用 `NavigationTransition`（组合 `Navigator` 与可打断边缘侧滑返回）、`TabTransition`、`PageStage` 及 `App::{current_page, transition, build_page}`（`ActiveTransition`、`DualTransitionStyle`、`PageToken`）复用双槽树与双命令表进行条带级并发双页合成（1× `MAX_NODES`、零全屏像素帧缓冲、支持拖动停在半途时两页控件内容同步实时更新与固定页眉/底栏静止）。

### 4. L565 v1/v2 压缩纹理、渐变、旋转与硬件 2D 加速
- **位图打包 v1/v2**：`liuli-image` 支持 `--v2`、`--rle`（行索引行程压缩）、`--alpha4`、`--mask-a4`、`--indexed4`、`--indexed8`、`--dither` 与 `--chroma-key <hex>`；对应渲染标志 `L565_FLAG_CHROMA_KEY`、`L565_FLAG_ALPHA4`、`L565_FLAG_RLE`、`L565_FLAG_MASK_A4`、`L565_FLAG_INDEXED4`、`L565_FLAG_INDEXED8`。
- **流式解码与特效**：`StoredBitmap` 直接从 `ReadAt` 流式解包并逐条带绘制，无需整图驻留 RAM；`WidgetCanvas::gradient_rect`（`GRADIENT_HORIZONTAL` / `GRADIENT_VERTICAL` / `GRADIENT_DIAGONAL`）绘制平滑渐变矩形；`bitmap-pivot` 提供 `BitmapView::around_pivot` 零拷贝轴心旋转。
- **硬件屏幕旋转与 2D 加速**：`RotatedDisplaySink<S, MAX_PIXELS>` 按 `Rotation::{Deg0, Deg90, Deg180, Deg270}` 零堆分块旋转输出；`DrawAccel`（`SoftAccel` 为纯软件默认实现）结合 `render_band_with_accel` 可接入 MCU 2D 填充/混叠外设（如 DMA2D）。

### 5. 零堆多语言国际化（i18n）
- 运行时核心：`LocaleTable::new(code, entries)`、`TextKey(u16)`、`LocaleId(u8)`、`LocaleTable::resolve`（自动回退到默认语言）、`TemplateDisplay`、`format_template`（支持 `{0}` 位置参数及 `{{`/`}}` 转义）、`locale_layout_dir` 以及 `plural_en` / `plural_cjk` / `plural_fr` / `plural_ar` / `plural_slavic` / `plural_for_locale`。
- 离线编译检查：`python tools/liuli-i18n.py --input locales/ --output src/i18n_gen.rs --check` 校验各语言键完整性与占位符一致性，生成零堆只读 Rust 常量与静态表。

### 6. 开箱即用显示与触摸驱动（`liuli_render::drivers`）
实现薄适配器 `DisplayCmdBus` 与 `PanelConfig` 后即可直接使用内置面板驱动（彩色驱动均实现 `ByteWindowBus`，单色与墨水屏提供行页刷屏或 `PagedMonoSink` 适配）：
- **彩色 MIPI-DCS 面板驱动**：`St7789`、`Ili9341`、`Ili9488`、`Gc9a01`、`Rm67162`。
- **单色与电子纸驱动**：`Ssd1306`、`Sh1106`、`St7565`、`Ssd1680`（含 `EpdRefreshMode`）。
- **触摸解码与校准**：`Gt911Decoder`、`Ft3168Decoder`、`Cst816Decoder` 与电阻屏固定点仿射校准器 `Xpt2046Calibrator`，可直接把原始寄存器数据喂给 `TouchTracker`。

### 7. 模拟器性能分析、热刷新与 Figma 工作流
- **实时性能分析与文件监听**：`host/sim` 提供 `FrameProfile`（保留最近 64 帧耗时与脏面积统计，`GET /api/profile`）与 `FileWatcher`（通过 `PreviewServer::watch_path` 注册，暴露 `GET /api/watch`）；浏览器预览面板提供“性能 HUD”开关与自动刷新轮询。
- **设计到代码**：参见 [Figma 设计到代码工作流](figma-workflow.md)。

### 8. 第三方设计系统扩展缝（`design-system` 特性）
启用 `design-system`（或按需开启 `overlays`、`surfaces`、`part-painters`、`interactions`、`layout-plus`、`scroll-coord`）后，应用与控件包可完全通过公开接口构建任意风格规范（含 MD1 等）：
- **多层弹层与锚定气泡**：`Children::overlay(key, OverlayPolicy::{Modal, LightDismiss, Modeless}, ...)`、`Children::set_anchor(key, AnchorSpec)`、`Children::set_z_index(key, z)` 与嵌套模态焦点栈。
- **质感表面与圆角**：`CornerRadii` 四角独立圆角、`SurfaceStyle::with_dual_shadow`、`PressDepth::lift`、`SurfaceStyle::reveal`、`BitmapView::cropped` + `ImageFit`、`PartStyle::on(state, PartStyle::new().corners(radii))` 按状态插值圆角，以及 `WidgetCanvas::{radial_gradient, radial_border, gradient_border}`（`RadialGradient` / `GradientBorder` 命令）。
- **离屏图层变换与背景材质**：`layers` 特性支持 `Layer::{with_scale_permille, with_saturation_q3, with_noise, with_blend_mode}`、`LayerBlend::{Normal, PlusLighter, Multiply}`，以及 `Children::animate_layer_transform`（缩放到 250‰..=2000‰ 并联动命中反投影与高斯背景模糊最高 `r=24`）。
- **Part 定制与交互扩展**：`WidgetPart::{Background, Foreground}`、`WidgetBehavior`（`measure` / `layout` / `paint` / `on_pointer`）、`WidgetCanvas::{measure_text, ascent, line_height, line_text}`、`RawInput::PointerHover` / `VisualState::HOVERED`、`Children::set_proximity_hover` + `WidgetCanvas::hover_origin()` 邻近悬停感知、`Children::set_edge_pan(key, EdgeMask, width_px)` 边缘拖拽抢占、`StateMotionMask` 多通道并发状态动效、`Children::set_hit_slop` / `set_paint_overflow` 与抬手保留 `PaintState::press_origin`。
- **高级布局与物理联动**：`Align::Baseline`、`AspectRatio`（`set_aspect_ratio`）、`ScrollY` 粘性吸顶（`set_sticky`）、`HeroTransition` + `LayoutContext::{previous_rect, current_rect}`、`Presence` / `presence(...)`、`SpringDetents` 与 `App::NESTED_SCROLL`（`on_pre_scroll` / `on_overscroll` / `on_scroll_update`）。
- **双页并发转场（`page-transitions` 特性）**：`ActiveTransition`、`DualTransitionStyle::{PushLeft, PushRight, PushUp, PushDown, CoverLeft, CoverRight, CrossFade}`、`PageToken`、`Children::{page_stage, set_page_stage}`、`Engine::{is_transitioning, render_frame}`、`RenderFrame` / `DualTransitionFrame` / `EdgeShadow` / `EdgeSide` / `LayerSlice`，以及高层控制器 `NavigationTransition`、`TabTransition`、`PageStage`（同步刷屏与异步 DMA 均零全屏缓冲支持）。
- **设计系统控件扩展与解耦主题包**：`liuli_widgets::{ink, scroll_ext, overlays, physics}` 提供基础语义控件；可选包 `liuli-themes` 通过公开接口实现 MD1、MD2、MD3（Material You）、iOS、Fluent 和单色六套主题。交互示例使用 `liuli_widget_demo::theme_showcase::ThemeShowcaseApp`。可通过 `cargo test --release -p liuli-widget-demo --features desktop,enhanced --test theme_showcase` 在仓库回放指针、按键和旋钮。

## 版本与兼容性

1.0.0 沿用 RC1 已冻结的应用、组件与资源接口。应用、控件、模拟器、资源工具和参考板使用同一个 SDK 版本。升级时先保留原 LF4 和应用回放，再在新 SDK 的供应目录中构建并核对它们。安装包自带 liuli-sim 命令，可在空目录内重放两个 v0.2 应用。打包验收会把 12 幅输出和原始 PPM 逐字节比较。

~~~
tools/bin/liuli-sim replay vendor/liuli-settings-sim-1.0.0/tests/fixtures/settings.events --out shots/settings --format ppm
tools/bin/liuli-sim replay vendor/liuli-settings-sim-1.0.0/tests/fixtures/terminal.events --out shots/terminal --format ppm
~~~

| 接口或数据 | 1.0 兼容约定 |
|---|---|
| 应用 SDK 与正式控件 API | 1.x 中保持已有公开调用和事务行为。破坏已有调用的变更随新主版本发布，并给出迁移示例。 |
| 字体与图片 | LF4 v1/v2、L565 v1/v2 按各自文件头选取解码器。格式变更引入新的版本头。保留旧字库与像素对照。 |
| 操作回放 | 旧 .events 使用原入口。新预览事件在首行声明 liuli-trace 1，时间单位为毫秒。未知版本会返回错误。 |
| 平台后端 | 基础档保持有界存储和零堆。增强特性单独启用。每个支持平台用相同的逻辑坐标与裁剪规则验证。 |
