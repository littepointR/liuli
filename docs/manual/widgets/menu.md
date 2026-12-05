# 虚拟树形菜单

:::lead
常量闪存声明百项深层级联菜单，内存中仅维持打开路径与当前可见窗口行。
:::

:::specs
分类: 导航架构 | 节点: 视口窗口行 | 状态: 随最大路径深度和动效配置变化（零堆） | 单色: 原生单色流直接刷出缓冲
:::

:::playground wg-menu

## 视觉表现

:::cards
@item 只读菜单与可选动效 | 单色页面
菜单项可以声明在只读常量区。应用启用单色流布局的动效特性后，单色页可以为反白游标和进度条设置弹簧过渡。
@item 宽双栏与窄单栏自动切换 | 版面形态
依据菜单获分配的宽度，大屏自动展开左右分栏同步预览上下级并挂载翻页转场，启用动效后，单栏菜单可以滑动切换层级。
:::

## 交互方式

:::cards
@item 分支钻取、按压反馈与路径记忆 | 导航锚点
应用将按压状态传给单色页后，选中框会在动效启用时收缩。激活分支会进入下级并聚焦首项，返回时恢复上级的选中项和滚动偏移。
@item 统一事件分发与按需停帧 | 强类型输出
触摸与旋钮输入由菜单处理器统一仲裁，区分翻层、叶子动作与深度边界；弹簧全数落定瞬间自动清零时钟调度，静止画面保持零轮询。
:::

## 接入示例

:::tabs
@tab 页面 DSL
```rust
const ITEMS: &[MenuItem<'static, AppAct>] = &[
    MenuItem::branch(1, "显示与亮度", SUB_DISP),
    MenuItem::action(2, "恢复出厂", AppAct::Reset),
];
const MENU: Menu<'static, AppAct, 16, 480, 28> = Menu::new(Key(100), ITEMS, "返回");

page! { page MAIN_MENU(Key(1)) {
    theme: Theme::DARK;
    Column {
        // 控件使用已声明菜单和当前导航状态
        liuli_widgets::dsl::Menu { menu: MENU; state: &model.menu_state; } => |ev| {
            MENU.contains_key(ev.key).then_some(Msg::MenuAction(ev))
        };
    }
}}

// impl App 内集成单双栏自适应排版、滚动同步、返回拦截与 menu-motion 翻页转场：
page! { interactions(m) {
    layout(cx) => MENU.resolve_layout(&mut m.menu_state, cx, m.theme);
    layout_committed() => m.menu_state.layout_committed();
    scroll(k, y) if MENU.owns_scroll_key(&m.menu_state, k) => Some(Msg::MenuScroll(k, y));
    back(focus) if MENU.can_back(&m.menu_state, focus) => Some(Msg::MenuBack);
    animate(MENU.key) => m.menu_state.animation_slot();
}}
```
@tab 单色流式页 DSL
```rust
use liuli_widgets::flow::{FlowLayout, page};

// 同一份结构声明兼顾彩屏保留树与 128×64 1bpp 单色直出缓冲：
pub const PAGE: FlowLayout<6> = page! {
    Column(Key(801)) {
        Row(HEADER) {
            Title(TITLE) {}
            ProgressBar(GAUGE) {}
        }
        Menu(MENU) {}
        Label(HELP) {}
    }
};

// 启用 flow-motion 后可使用异速弹簧反白焦点、按压内缩、进度条弹簧与双页水平滑动：
let mut mono_page: MonoPage<'static, 6, 3, 1> = MonoPage::new(&PAGE, style, SCREEN)
    .with_rtl(is_rtl);
mono_page.pressed(down, now);
mono_page.draw(&mut frame, &values, MENU, now);
// 触摸页边软键与菜单条目的统一布局命中：
let hit = mono_page.on_pointer_with_softkeys(&mut mono_menu, ev, now);
```
@tab Rust 构建与事件
```rust
// presentation 支持 MenuPresentation::{Auto, SinglePane, SplitPane}
ui.raw().show(MENU.component(&model.menu_state, theme))?;

match MENU.handle(&mut model.menu_state, ev, theme, now) {
    MenuOutcome::Navigated => { /* 钻取子级或返回父级 */ }
    MenuOutcome::Action(act) => { /* 分发叶子业务操作 act */ }
    MenuOutcome::DepthLimit | MenuOutcome::Ignored => {}
}
// 彩屏保留树开启 menu-motion 翻页转场：
model.menu_state.bind_animation(MENU.key, bind);
```
:::

真实工程实例：[共享流式菜单页 `flow::page!`](../../../apps/menu-demo/src/lib.rs) · [单色菜单与流式页](../../../apps/mono-demo/src/pages.rs) · [U545 OLED 板级单键驱动](../../../boards/nucleo-u545re-q/src/animated.rs)

## 接口速查

### 特殊属性与语义约束

- **键空间步距与常量容量泛型**：`Menu<'a, A, ITEMS, HEIGHT, MIN_ROW>` 的泛型参数分别约束单层最大条目数 `ITEMS`、规划参考高度 `HEIGHT`（默认覆盖 `u16::MAX`）和最小行高 `MIN_ROW`（默认 `16 px`）。每个条目 `id: u16` 在整棵树内须全局唯一且按 `key + (id + 1) * 8` 预留 `8` 个连续 `Key`，勿与场景中其他控件重叠。运行期动态加载菜单时，需用 `with_text_budget::<BYTES, _>(...)` 显式声明窗口文本字节预算。
- **自适应单双栏切换**：当宽度高于 `pane_width` 且 `MenuPresentation` 为 `Auto` 或 `SplitPane` 时自动展开左右双栏；须在 `interactions` 中配置 `layout(cx)`、`layout_committed()` 与 `scroll(k, y)` 以同步宽度变更与可见锚点滚动偏移。
- **流式同构 DSL (`flow::page!`)**：支持 `Column`、`Row`、`Title`、`ProgressBar`、`Menu`、`Label` 六类节点，编译期校验父子拓扑与键唯一性；彩屏端调用 `PAGE.mount` 接入保留树，`1bpp` 端由 `MonoPage` 与 `MenuPainter`（支持 `with_rtl` / `with_inset`）按实际排版矩形直出像素并支持 `on_pointer_with_softkeys`。

### 页面 DSL 语法

```rust
// 保留树页面引用菜单组件：
liuli_widgets::dsl::Menu { menu: MENU; state: &m.menu_state; } => decoder;

// 同构流式页定义（liuli_widgets::flow::page!）：
pub const PAGE: FlowLayout<5> = liuli_widgets::flow::page! {
    Column(Key(801)) {
        Row(HEADER) { Title(TITLE) {} ProgressBar(GAUGE) {} }
        Menu(MENU) {}
    }
};
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `MenuItem::branch` / `MenuItem::action` | 声明只读菜单节点 | 每条 `u16` 标识必须在整棵菜单内唯一 |
| `Menu` / `MenuState::<DEPTH>` / `MenuController::<DEPTH>` / `MenuPresentation` | 虚拟化分层菜单控制与状态打包控制器 | 每个节点预留 `8` 个连续 `Key` (`key + (id + 1) * 8`)；自动同步引擎焦点与选中项并支持 `handle`/`input`/`scroll`/`local_back`/`bind_animation` |
| `MenuOutcome<A>` | `Navigated` / `Action(A)` / `DepthLimit` / `Ignored` | 分离导航切换与业务叶子回调 |
| `MenuPainter` / `MonoPage` / `MonoPagePointer` | 单色直出菜单绘制器与流式单色页（支持 LTR/RTL 镜像与布局驱动指针命中） | `select_item_by_id` 与 `on_pointer` / `on_pointer_with_softkeys` 基于实际布局矩形命中 |
| `FlowLayout` / `FlowItem` / `Control` / `FlowValues` / `PageTransition` / `MonoFrame` | 流式页定义与单色同源输出 | 兼顾彩屏保留树与极简硬件直出 |
