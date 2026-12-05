# 页面 DSL 与数据绑定

:::lead
纯安全声明式页面宏在宿主机编译期完成结构校验与容量折叠，自动区分只读固定页表与受作用域保护的动态构建函数，配合字段订阅、槽位内容、可复用片段与分组交互路由实现零解释器开销的响应式界面。
:::

:::specs
模块: 声明式页面宏 | 特性门: 默认页面语法 (局部更新需 output-routing) | 运行时解释器: 无 (编译期展开) | 覆盖范围: 21 类原生节点 · 75 个控件构建器 · 29 类应用钩子
:::

:::playground hero-showcase

## 工作原理

:::cards
@item 固定页与动态页自动分流 | 编译期静态决策
页面宏在编译器检查节点种类、父子层次、数值范围与字段读写依赖。若整棵树仅由原生节点、常量尺寸、静态循环及可独立路由的输出属性构成，宏自动生成只读常量固定页表，连主模型结构也不常驻重算；一旦包含条件分支、有界列表、局部变量或复合控件构建器，宏切换为带精确脏源掩码的动态构建函数，且未变化分支跳过建树。
@item 一次遍历同时生成构建与分发 | 动作路线零重算
包含局部条件与受控行循环的片段或槽位会在同一轮编译展开中分别导出建树闭包与动作解码分支。事件派发时直接比对显式键或通过查表反推业务主键，既不构造屏幕之外的虚拟列表行，也不把只读用于消息编码的模型字段引入页面重布局依赖。
:::

:::steps
### 1. 声明模型数据源与页面结构
先在模型上用输出源声明需要订阅局部刷新的字段或投影键，再用页面宏以花括号嵌套描述根节点、容器、原生叶子控件以及复用的组合控件，使用比例撑满、内容自适应或显式像素表达布局意图。

### 2. 主题借用筛选与字段局部路由
页面主题支持直接指定静态预设或按条件在多个命名预设间切换。固定页在运行时只保存极小的主题索引号，切换分支之外的参数变化不触发整页重挂；模型字段发生修改并返回变更掩码后，引擎仅重算并局部提交受影响的叶子属性。

### 3. 槽位插槽、可复用片段与交互路由器
对虚拟列表行、表单尾部或弹层正文，通过带键反查函数的槽位原语直接注入声明式子树；多处复用的带事件子树抽离为强类型片段；指针、滚动、输入法编辑、自定义测量、自绘及动画等二十九类应用钩子在独立交互路由器块内按需生成，未声明的回调零代码生成。
:::

## 典型用法

`Button(KEY) { … }` 和 `Checkbox(KEY) { … }` 使用同一种声明。用 `use liuli_widgets::dsl::*;` 导入控件名，直接在控件内写 `activated => …;` 等动作。应用也可用 `#[liuli::page_widget(name = Battery)]` 为自己的控件提供相同入口。

:::tabs
@tab 固定页与字段订阅
```rust
#![no_std]
use liuli::prelude::*;
use liuli_widgets::Theme;

#[derive(Default)]
pub struct DeviceModel {
    light: bool,
    brightness: i16,
}

pub enum Message {
    Theme,
    Brightness(i16),
}

output_sources! {
    struct Input for DeviceModel {
        Brightness: i16 => brightness,
        Light: bool => light,
    }
}

const ROOT: Key = Key(1);
const THEME: Key = Key(2);
const READOUT: Key = Key(4);
const BRIGHTNESS: Key = Key(5);

page! {
    page CONTROLS(ROOT) {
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
            Label(READOUT) {
                text: "{brightness:>3}%";
                max_lines: 1;
            }
            Slider(BRIGHTNESS) {
                range: 0..=100;
                value: brightness;
                changed(v) => Message::Brightness(v);
            }
        }
    }
}

impl App for Device {
    type Model = DeviceModel;
    type Msg = Message;
    CONTROLS!();

    fn update(model: &mut DeviceModel, msg: Message, _: InstantMs) -> Change {
        match msg {
            Message::Theme => Input::Light.set(model, !model.light),
            Message::Brightness(v) => Input::Brightness.set(model, v),
        }
    }
}
```
@tab 动态子树与有界列表
```rust
const SAMPLES: [u32; 3] = [11, 22, 33];
const fn row_key(id: u32) -> Key { Key(2000 + id * 8) }

page! {
    page RECORDS(ROOT) {
        inputs: Fields;
        theme: Theme::DARK;
        ScrollY {
            Column {
                if open {
                    for id in rows.iter().copied() bounded(3, |i| SAMPLES[i]) {
                        Button(row_key(id)) {
                            text: "记录 {id}";
                            activated => Msg::Select(id);
                            long_pressed => Msg::Inspect(id);
                        }
                    }
                } else {
                    Label { text: "已收起"; }
                }

                match mode variants([Mode::List, Mode::Detail(SAMPLES[0])]) {
                    Mode::List => { Label { text: "列表模式"; } }
                    Mode::Detail(id) => {
                        let caption = ui.text_fmt(format_args!("条目 #{id}"))?;
                        Button { text: caption; activated => Msg::Open(id); }
                    }
                }

                for i in 0..3usize {
                    Label(Key(50 + i as u32)) { text: TAGS[i]; }
                }
            }
        }
    }
}
```
@tab 组合控件、槽位与片段
```rust
// 1. 定义可复用的带动作片段（可选指定继承父级主题类型）
fn details(model: &Model, id: u32) -> impl Fragment<Msg, Theme> + '_ {
    page! { fragment::<Theme>(Key(300 + id * 16)) {
        inputs: Fields;
        Label { text: "详情"; }
        ProgressBar { value: level; }
        if model.can_save {
            Button { text: "保存"; activated => Msg::Save(id); }
        }
    }}
}

// 2. 控件库发布可导入的控件名称与插槽参数
#[liuli::page_widget(name = AccessoryBar)]
pub fn accessory_bar(
    ui: &mut Children<'_, '_>,
    leading: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    trailing: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    leading(ui)?;
    trailing(ui)
}

// 3. 在页面中调用具名参数控件、slot!、ThemedUi 作用域与片段引入
page! { page PANEL(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        include details(model, model.selected);
        AccessoryBar {
            leading: slot! { Label { text: "记录"; } };
            trailing: slot! { Button { text: "保存"; activated => Msg::Save(model.selected); } };
        }
        ThemeScope { style: Theme::LIGHT; content: slot! {
            Label(Key(901)) { text: "亮色局部作用域"; }
        }; }
        VirtualList {
            keys: [Key(70), Key(71), Key(72)];
            count: 1000; row_height: core::num::NonZeroU16::new(24).unwrap();
            offset: model.offset; viewport: 120;
            row: slot! { |index| from |key: Key| key.0.checked_sub(1000).filter(|i| *i < 1000);
                Button(Key(1000 + index)) { height: Px(24); text: "Row {index}"; activated => Msg::Select(index); }
            };
        }
        Dialog { keys: DLG_KEYS; spec: spec; } => decode_dlg;
    }
}}
```
@tab 交互路由与单色流式页
```rust
impl App for EditorApp {
    type Model = EditorModel;
    type Msg = EditorMsg;
    EDITOR_PAGE!(model(Fields::read));

    page! { interactions(m) {
        pointer(KEYBOARD, ev) => Some(EditorMsg::KeyboardPointer(ev));
        scroll(LIST, y) => Some(EditorMsg::Scroll(y));
        text(EDITOR, input, _) if m.editing => Some(Fields::Editor.edit(m, |e| e.apply(input)));
        text_target(KEYBOARD) => EDITOR;
        back(Some(MENU_KEY)) => Some(EditorMsg::MenuBack);
        animate(SHEET) => &mut m.sheet;
        layout(cx) => m.list.sync_layout(cx, LIST);
    }}
}

// 同构声明保留树与 1bpp OLED 的单色流式页面（liuli_widgets::flow::page!）：
pub const FLOW_PAGE: liuli_widgets::flow::FlowLayout<6> = liuli_widgets::flow::page! {
    Column(Key(801)) {
        Row(HEADER) {
            Title(TITLE) {}
            ProgressBar(GAUGE) {}
        }
        Menu(MENU) {}
        Label(HELP) {}
    }
};
```
:::

## 配置速查

### 入口形态与主题规则

| 声明原语 | 返回类型 / 展开位置 | 核心用途与约束 |
|---|---|---|
| `page! { page NAME(ROOT) { ... } }` | 生成静态页或动态页构建器及 `NAME!` 宏 | 仅含原生固定节点/常量布局/可路由绑定时折叠为 `FixedPage`（ROM 只读表），否则自动退为动态构建函数 |
| `fixed_page! { page NAME(ROOT) { ... } }` | 编译期强制校验为静态 `FixedPage` | 若误写动态分支、组合控件或运行时属性，宏直接报错拦截，适合极端低体积固定界面 |
| `NAME!();` / `NAME!(model(Fields::read));` | 在 `impl App` 内展开 | 生成 `ViewState`、`OUTPUT_VIEW` 和 `on_action`；后者改用 `OutputView::model` 借用全模型构建并支持局部输出刷新 |
| `page! { scene(ROOT) { ... } }` | 实现 `Scene`（含动作时兼实现 `ActionRoute<Msg>`） | 嵌入传统 `App::view`，用 `scene.dispatch(event)` 转发动作；支持 `values:` 与 `on_action:` |
| `page! { children(ui) { ... } }` | 向已有 `Children` 挂载子树（含动作时返回解码闭包） | 在局部辅助函数或组件内部用声明式语法构建子元素，支持 `let` 与 `values:` |
| `page! { fragment::<Theme>(base_key) { ... } }` | `impl Fragment<Msg, Theme> + '_` | 可在命名页、`scene` 或其它片段中通过 `include expr;` 多次复用，省略键自动派生自 `base_key` |
| `inputs: Group;` / `theme: Expr;` / `on_action: fn;` | 写在根节点顶部 | 在多个静态预设间用 `if`/`match` 切换时仅保存枚举标签且借用预设；若读取模型动态字段构造主题则在相应字段变化时重挂 |

### 全部原生节点与专有属性

| 类别 | 节点名 | 默认语义与专有属性 |
|---|---|---|
| 根与容器 | `page` 的根节点、`Column`、`Row`、`Wrap`、`Stack` | 页面自身是根，默认填满视口 `(Fill, Fill)`，可设 `theme_id`；`Column` 专有 `gap`、`justify` 及双向简写 `align: Start/Center/End`（不混用单轴）；通用容器属性含 `dir`、`align_cross`、`clip_children`、`monochrome` |
| 滚动与遮罩 | `ScrollX`、`ScrollY`、`Modal` | 滚动容器支持 `scroll_policy`、`initial_scroll_offset`（直属子项主轴禁止 `Fill`）；`Modal` 专有 `overlay_policy: OverlayPolicy::{Modal, LightDismiss, Modeless}` 与 `dismissed => ...` |
| 网格布局 | `Grid` | 等分列用 `grid_cols: n;`；轨道网格（`grid-tracks`）用 `tracks: &TEMPLATE;`；响应式断点（`responsive-grid`）追加 `breakpoint: &BREAKPOINT;`（必须同时提供 `tracks`） |
| 原生页签 | `TabBar`、`Tab`、`TabPanel` | `TabBar` 默认 `FocusScope::GroupImmediateWrap` 并支持 `tab_layout: TabLayout::{Scroll, Wrap, Columns}`；`Tab` 默认 `InputSpec::TRIGGER` 并支持 `text`/`icon`/`checked`；`TabPanel` 支持 `active_tab: Key;` |
| 原生扩展与直传 | `CustomContainer`、`Native` | `CustomContainer` 承载自定义子项布局；`Native(key) { kind: NodeKind::...; props: node_props; }` 直接透传 `NodeKind` 与完整 `NodeProps` 并保留部分输出订阅 |
| 通用尺寸与外观 | 全部节点 | `width`/`height`（支持 `Fill`、`Fill(w)`、`Content`、`Px(px)` 或 `Length`）、`size: (w, h)`、`padding: 0` 或 `EdgeInsets`、`bg`、`border: (c, w)`、`radius`、`smooth_corners`、`parts`、`visible`、`geometry`、`style_source`、`state_motion`、`state_motion_channels`、`reduced_motion` |
| 文本与按钮 | `Label`、`Button` | 共享 `text`、`icon`、`font`、`text_align`、`wrap`、`ellipsis`、`max_lines`、`fit_font`、`line_spacing`、`letter_spacing`、`underline`、`strikethrough`、`text_gamma`、`subpixel`、`fg`、`palette`；`Button` 默认 `InputSpec::TRIGGER`，专有 `variant`（6 语义变体）与 `checked` |
| 数值与进度 | `Slider`、`Toggle`、`ProgressBar`、`Sparkline` | `Slider` 默认 `focusable(true)`、`range: 0..=100`、`step: 1`、`PointerCaptureMode::LinearX`，可用 `track: SliderTrack::ARC` 切换为圆弧轨道；`Toggle` 默认 `InputSpec::TOGGLE`；`ProgressBar` 绑定 `value`（`Output::progress`）；`Sparkline` 绑定 `samples: ring;` |
| 自绘叶子 | `Custom` | 结合 `geometry`（`WidgetBehavior`）或 `App` 交互中的 `paint`/`measure` 实现自定义视觉，配合 `revision`、`samples`、`widget: LeafUpdate::new()...` 或 `input` 完成增量驱动与输入路由 |

### 后挂载布局与图层修饰属性

以下属性用于原生容器或叶子节点，在节点挂载后调用对应的 `Children` 操作。提供单键的库控件同样支持 `apply`、`output` 和 `outputs`。复合控件有多个目标时，使用 `bind 子键 => &PROGRAM;` 绑定具体子节点。

| DSL 属性名 | 对应 `Children` 操作与用途 |
|---|---|
| `margin` / `offset` / `constraints` / `aspect_ratio` | `set_margin`（外边距）、`set_offset`（绘制与命中偏移）、`set_layout_constraints`（`(min_w, max_w, min_h, max_h)`）、`set_aspect_ratio`（宽高比） |
| `sticky` / `anchor` / `z_index` | `set_sticky`（滚动吸顶）、`set_anchor`（`AnchorSpec` 防裁切停靠）、`set_z_index`（堆叠次序 `i8`） |
| `hit_slop` / `paint_overflow` / `proximity_hover` / `edge_pan` | `set_hit_slop`（扩大触控热区）、`set_paint_overflow`（越界描边/阴影像素）、`set_proximity_hover`（邻近微光半径）、`set_edge_pan`（边缘拖拽触发） |
| `surface` / `layout_motion` / `flow_collapse_y` | `decorate`（注入 `SurfaceStyle` 材质与投影）、`set_layout_motion`、`set_flow_collapse_y`（`CollapsingHeader` 折叠联动） |
| `part_overlay` | `style_parts`（在节点已有的部件样式之上合并覆盖） |
| `layer` / `layer_transform` | `animate_layer(opacity, turn)` 与 `animate_layer_transform`（`layers` 特性下驱动透明度与 3D/矩阵变换） |
| `revision` / `custom_target` | `set_custom_rev`（标定自绘内容版本号）与 `set_custom_target` |
| `apply` | 在节点挂载后执行修饰调用 `apply: model.swipe_back.attach(interactive);`（宏自动在首位注入 `(ui, node_key, ...)`） |

### 字段订阅与内联事件

- **局部可路由属性**：`text: "亮度 {brightness:>3}%";`（遵循 Rust 格式化，字面花括号写 `{{`/`}}`）、`value`、`checked`、`fg`、`palette`、`samples`、`widget: LeafUpdate::new().value(v).checked(on)`、`output: &PROGRAM`、`outputs: [&A, &B]`（两个输出不得写同一属性），以及独立语句 `bind target_key => &PROGRAM;`。当 `props:` 与绑定混用时，按 `主题预设 < 显式属性 < 输出绑定` 生效。
- **9 类内联事件与自动输入标志**：在控件块内直接写 `activated => Msg::...;`、`changed(v) => Msg::...(v);`、`toggled => ...;`、`dismissed => ...;`、`swiped_left => ...;`、`swiped_right => ...;`、`long_pressed => ...;`、`adjusted(delta) => ...;`、`navigated(dir) => ...;`。若节点未显式覆盖 `input:`，声明 `long_pressed`、`swiped_*`、`toggled`（非 `Toggle` 节点）或 `navigated` 会自动为 `InputSpec` 开启对应标志；`Button` 与 `Label` 不允许声明 `changed(v)`。
- **复合控件命名与槽位语法**：`ControlName { param: expr; ... } => decoder;` 按公开函数参数名传递，支持 `theme` 省略继承；内容回调传 `slot! { ... }` 或带业务反查的行槽 `slot! { |idx| from lookup_fn; ... }`（行根须显式提供稳定业务键）。`include` 复用已经声明的片段并转发其事件；`bind` 给已有节点绑定输出。

### 应用交互钩子速查

在 `impl App` 中编写 `page! { interactions(m) { ... } }`，共支持以下 29 类钩子（同一钩子的多条匹配分支按顺序生成 `match`）：

| 类别 | 可用钩子名称 | 自动联动与说明 |
|---|---|---|
| 输入与焦点导航 | `action(ev)`、`back(focus)`、`pointer(key, ev)`、`transform(key, g)`、`text(key, input, now)`、`text_message(key, input)`、`text_target(focus_key)`、`focus_lost(scope, lost, next, now)`、`tab_key(key)` | `text`/`text_message` 与 `transform` 自动使用相同的 `key` 和 `if` 守卫生成 `accepts_text` 与 `accepts_transform`；`text` 返回 `Option<Change>`，`text_message` 返回 `Option<Msg>` |
| 滚动与嵌套联动 | `scroll(key, offset)`、`scroll_controller(key)`、`pre_scroll(key, delta, phase, now)`、`overscroll(key, unconsumed, at_end, phase, now)`、`scroll_update(update, now)` | 声明 `pre_scroll`、`overscroll` 或 `scroll_update` 时自动设置 `const NESTED_SCROLL: bool = true;` |
| 自适应布局与自绘 | `layout(cx)`、`layout_committed()`、`measure(key, font, available, metrics)`、`layout_custom(key, child_sizes, available, out_rects)`、`paint(key, props, canvas)`、`paint_override(key, kind, props, state, canvas)`、`sources(key)` | 声明 `layout` 时自动设置 `const ADAPTIVE_LAYOUT: bool = true;`；`sources(key)` 对应 `App::custom_view_sources`（返回字段脏掩码或 `0`） |
| 页面记忆生命周期 | `page_id()`、`page_restore(id)`、`page_committed(id, focus, scroll_key, offset)` | 与 `Tabs`、`Navigator` 及跨页焦点/滚动恢复协同 |
| 动画与定时器 | `animate(key) => &mut m.anim;`、`animate_with(visitor);`、`paint_only(key)`、`animation_change(key)`、`deadline(now)`、`timer(now)` | `paint_only`（`animation_paints_only`）可跳过动画布局重排；`animate_with` 适于委托多个子控制器批量注册 |

> [!TIP]
> 完整可运行参考：[设备应用模板](../../../templates/device-ui/src/lib.rs) · [页面 DSL 全特性消费者测试](../../../checks/capacity-consumer/tests/page_dsl.rs) · [75 个控件参数契约测试](../../../crates/widgets/tests/page_widgets.rs) · [SDK 页面 DSL 专节](../../sdk.md#页面-dsl节点绑定和动作)
