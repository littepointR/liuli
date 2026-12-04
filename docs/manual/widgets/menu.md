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
@tab 声明菜单
```rust
const ITEMS: &[MenuItem<'static, AppAct>] = &[
    MenuItem::branch(1, "显示与亮度", SUB_DISP),
    MenuItem::action(2, "恢复出厂", AppAct::Reset),
];
const MENU: Menu<'static, AppAct, 16, 480, 28> = Menu::new(Key(100), ITEMS, "返回");

// presentation 支持 MenuPresentation::{Auto, SinglePane, SplitPane}
ui.raw().show(MENU.component(&model.menu_state, theme))?;
```
@tab 事件响应
```rust
match MENU.handle(&mut model.menu_state, ev, theme, now) {
    MenuOutcome::Navigated => { /* 钻取子级或返回父级 */ }
    MenuOutcome::Action(act) => { /* 分发叶子业务操作 act */ }
    MenuOutcome::DepthLimit | MenuOutcome::Ignored => {}
}
// 也可直接使用 MENU.input / MENU.scroll / MENU.arrange
// 在 App::layout_committed 中调用：model.menu_state.layout_committed();
```
@tab 单色流布局与动效
```rust
// 启用 flow-motion 后可使用异速弹簧反白焦点、按压内缩、进度条弹簧与双页水平滑动
let style = MonoStyle {
    title: MonoFont::new(bold_8x13()).unwrap(),
    body: MonoFont::new(medium_6x10()).unwrap(),
    inset: 2,
    gap: 3,
    row_height: 13,
    meter_height: 6,
    title_leading: 1,
};
let mut mono_page: MonoPage<'static, 6, 3, 1> = MonoPage::new(&PAGE, style, SCREEN);
mono_page.pressed(down, now); // 按压内缩反馈
mono_page.draw(&mut frame, &values, MENU, now); // 如需关闭可调用 mono_page.set_reduced_motion(true)

// 彩屏保留树开启 menu-motion 翻页转场：
model.menu_state.bind_animation(MENU.key, bind);
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `MenuItem::branch` / `MenuItem::action` | 声明只读菜单节点 | 每条 `u16` 标识必须在整棵菜单内唯一 |
| `Menu` / `MenuState::<DEPTH>` / `MenuController::<DEPTH>` / `MenuPresentation` | 虚拟化分层菜单控制与状态打包控制器 | 每个节点预留 `8` 个连续 `Key` (`key + (id + 1) * 8`)；自动同步引擎焦点与选中项并支持 `handle`/`input`/`scroll`/`local_back`/`bind_animation` |
| `MenuOutcome<A>` | `Navigated` / `Action(A)` / `DepthLimit` / `Ignored` | 分离导航切换与业务叶子回调 |
| `MenuPainter` / `MonoPage` / `MonoPagePointer` | 单色直出菜单绘制器与流式单色页（支持 LTR/RTL 镜像与布局驱动指针命中） | `select_item_by_id` 与 `on_pointer` / `on_pointer_with_softkeys` 基于实际布局矩形命中 |
| `FlowLayout` / `FlowItem` / `Control` / `FlowValues` / `PageTransition` / `MonoFrame` | 流式页定义与单色同源输出 | 兼顾彩屏保留树与极简硬件直出 |
