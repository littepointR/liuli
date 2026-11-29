# 虚拟树形菜单

:::lead
常量闪存声明百项深层级联菜单，内存中仅维持打开路径与当前可见窗口行。
:::

:::specs
分类: 导航架构 | 节点: 视口窗口行 | 状态: 48 字节 (零堆) | 单色: 原生单色流直接刷出缓冲
:::

:::playground wg-menu

## 视觉表现

:::cards
@item 常量分支与动态窗口 | 零膨胀构树
菜单项字典全数驻留只读常量区，运行时按窗口高度裁剪可见行并实例化节点，避免全量建树溢出节点池；流布局模式同步共享一套列表声明。
@item 宽双栏与窄单栏自动切换 | 版面形态
依据可用屏幕宽度，大屏自动展开左右分栏同步预览上下级，窄屏自动切为顶部带返回按钮的面包屑单栏推进视图。
:::

## 交互方式

:::cards
@item 分支钻取与路径记忆 | 导航锚点
选中子分支随即向下钻取并把焦点置于首项；每一层级都会自动记忆进入前的条目偏移，返回上一级时精准还原当时停留位置。
@item 统一事件分发成果 | 强类型输出
触摸与旋钮输入由菜单处理器统一仲裁，清晰区分仅内部翻层、叶子动作触发与达到最大深度边界三类结果；每项预留八个连续键段。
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
MENU.view(ui.raw(), &model.menu_state, viewport, theme)?;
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
@tab 流布局与动效
```rust
// 开启 menu-motion 后自动注入翻页动效：
model.menu_state.bind_animation(MENU.key, bind);

// 极简单色屏复用同一套 FlowLayout / FlowItem / FlowValues 直出 MonoFrame：
// Control::{Column, Row, Label, Title, ProgressBar, Menu}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `MenuItem::branch` / `MenuItem::action` | 声明只读菜单节点 | 每条 `u16` 标识必须在整棵菜单内唯一 |
| `Menu` / `MenuState::<DEPTH>` / `MenuPresentation` | 虚拟化分层菜单控制 | 每个节点预留 `8` 个连续 `Key` (`key + (id + 1) * 8`)；提供 `handle`/`input`/`scroll`/`arrange`/`layout_committed`/`bind_animation` |
| `MenuOutcome<A>` | `Navigated` / `Action(A)` / `DepthLimit` / `Ignored` | 分离导航切换与业务叶子回调 |
| `FlowLayout` / `FlowItem` / `Control` / `FlowValues` / `PageTransition` / `MonoFrame` | 流式页定义与单色同源输出 | 兼顾彩屏保留树与极简硬件直出 |
