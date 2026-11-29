# 输入、焦点与旋钮

:::lead
将触屏手势、五向按键与机械旋转编码器统一抽象为操作语义，自动管理焦点显隐、长按连发与弹窗拦截。
:::

:::specs
模块: 输入与焦点引擎 | 特性门: 默认开启 (多指/手势可选) | 连发间隔: 400 ms 起步 · 80 ms 步进
:::

:::playground input-rotary-lab

## 工作原理

:::cards
@item 单点语义与硬件无缝互通 | 多模统一
无论是屏幕点击、旋钮左转右转还是按键长按，底层统一归纳为激活、切换、调值、步进、返回与长按六种意图，业务层无需关心硬件来源。
@item 触摸锁定与滚动防误触 | 碰撞仲裁
控件可声明不独占、横向锁定、纵向锁定或全向独占四种触摸捕获模式，从而防止水平滑动条在竖向长列表中被误拖。
:::

:::steps
### 1. 硬件采样与去抖归一化
底板驱动上报原始坐标、方向导航或编码器刻度增量，超过拖拽死区门槛后自动取消误触按压态。

### 2. 弹窗作用域与焦点走位
当确认框、底部选单或下拉列表打开时，系统自动隔离背景控件命中并将焦点环收束于浮层内部，关闭后记忆恢复原位置。

### 3. 旋钮步进与局部返回优先
旋钮先移动高亮焦点框，按下进入编辑锁定即可连续旋转加减数值；按下返回键时允许输入栏等控件优先执行退格或退出编辑。
:::

## 典型用法

:::tabs
@tab 旋钮与触屏共享响应逻辑
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (K_GAIN, ActionKind::SetValue(v)) => Some(Msg::Gain(v)),
        (K_GAIN, ActionKind::Adjust(s))   => Some(Msg::Gain(m.gain + s * 5)),
        (K_SAVE, ActionKind::Activate)    => Some(Msg::Save),
        (K_SHEET, ActionKind::Dismiss)    => Some(Msg::CloseSheet),
        _ => None,
    }
}
```
@tab 纯按键默认显示焦点 & 双指变换
```rust
let engine = Engine::new_in_place_with_focus(
    storage, uninit, model, fonts, size, now,
    InitialFocusRing::VisibleAt(Key(10)),
)?;

fn accepts_transform(_: &Model, k: Key) -> bool { k == K_CANVAS }
fn on_transform(_: &Model, _k: Key, g: TransformGesture) -> Option<Msg> {
    Some(Msg::Transform(g.translation, g.scale))
}
```
:::

## 配置速查

| 配置项 / 接口 | 默认值 | 说明 |
|---|---|---|
| `DRAG_THRESHOLD_PX` | `6 px` | 手指位移超出后取消按钮点击并转交滑动手势 |
| `REPEAT_DELAY_MS` / `REPEAT_PERIOD_MS` | `400 ms` / `80 ms` | 按住 `HoldKey::{Activate, AdjustPrev, AdjustNext}` 持续触发步进 |
| `PointerCaptureMode` (`None`/`LockX`/`LockY`/`Free`) | `None` | 控制触控滑动竞争仲裁，`EdgeMask` 支持边缘侧滑返回 |
| `App::local_back` / `InitialFocusRing` | `None` / `OnNavigation` | 拦截返回先退出子编辑，或纯硬件按键产品上电直接显示焦点框 |
