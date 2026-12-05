# 输入、焦点与旋钮

:::lead
通过开放式控件输入角色、板级硬件交互档案与物理外设归一化器，将触屏手势、五向按键、单按键与机械旋转编码器正交解耦并统一仲裁。
:::

:::specs
模块: 正交三层输入与焦点引擎 | 特性门: 默认开启 (多指/手势可选) | 静态内存增量: 0 字节
:::

:::playground input-rotary-lab

## 工作原理

:::cards
@item 开放角色预设与多段巡游 | 控件输入角色
控件通过开放结构体声明自身输入语义角色与内部子分段数，支持纯旋钮短按跳段并在末段自动完成退出，以及五向按键左右切段、上下改值。
@item 板级硬件档案自由组合 | 板级硬件档案
移植板子的用户通过开放结构体自由组合或微调板级内置模板，按需控制指针开关、首帧焦点环、单可编辑控件免确认直调以及防抖与连发阈值。
:::

:::steps
### 1. 硬件外设归一化与去抖
底板驱动可直接复用零堆单按键三段状态机与正交编码器脉冲分频器，过滤边沿抖动并产出统一的原始输入事件。

### 2. 弹窗作用域与焦点走位
纯电容触摸屏档案自动跳过焦点环维护，同时保留文本框点击与返回键关弹窗；旋钮档案在打开单滑块浮层时自动进入直调态。

### 3. 多段复合编辑与局部返回
对声明了多个内部子段的日期滚轮、网口地址与双滑块等复合控件，确认键按序巡游全部分段并在末段退出，五向键左右切段，返回键可随时退出。
:::

## 典型用法

:::tabs
@tab 板级档案与外设归一化
```rust
let profile = InputProfile {
    drag_threshold_px: 10, // 工业戴手套电阻/电容屏自定义死区
    ..InputProfile::TOUCH_ENCODER
};
let mut engine = Engine::<MyApp, _>::new_in_place_with_profile(
    storage, model, fonts, screen, InstantMs(0), profile,
)?;

let mut b1 = SingleButton::with_config(SingleButtonConfig::DEFAULT);
let mut wheel = RotaryDetent::new(4);
if let Some(ev) = b1.sample(gpio_b1_high, now).or_else(|| wheel.feed(qdec_delta)) {
    engine.dispatch(ev, now, false)?;
}
```
@tab 自定义控件声明 InputSpec
```rust
ui.custom(
    Key(10),
    NodeProps::new()
        .size(Length::Fill(1), Length::Px(32))
        .input(InputSpec::SCRUB_X.with_segments(3).with_long_press(true)),
)?;
```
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
@tab 页面 DSL 动作与交互路由
```rust
page! { page CONTROLS(Key(1)) {
    theme: Theme::DARK;
    Column {
        Slider(K_GAIN) {
            range: 0..=100; step: 5;
            changed(v) => Msg::Gain(v);
            adjusted(s) => Msg::Gain((model.gain + s * 5).clamp(0, 100));
        }
        Button(K_SAVE) {
            text: "保存";
            activated => Msg::Save;
            long_pressed => Msg::SaveAsPreset; // 未显式设 input: 时自动开启 long_press 标志
        }
        Toggle(K_MUTE) { checked: model.mute; toggled => Msg::Mute; }
    }
}}

page! { interactions(m) {
    pointer(K_CUSTOM, ev) if !ev.drag_exceeded() => Some(Msg::Tap(ev.local));
    transform(K_CANVAS, g) if m.zoomable => Some(Msg::Transform(g));
    back(Some(K_MENU)) => Some(Msg::Back);
}}
```
:::

## 配置速查

| 配置项 / 接口 | 默认值 | 说明 |
|---|---|---|
| `InputProfile` (`HYBRID`/`TOUCH_ONLY`/`ENCODER`/`KEYPAD`...) | `InputProfile::HYBRID` | 开放结构体，支持单指拖动阈值 `drag_threshold_px` 与独立双指捏合滞后 `pinch_slop_px`（默认 `0`），以及 `pointer`、`focus_nav`、`repeat_delay_ms` 等 |
| `InputSpec` (`TRIGGER`/`TOGGLE`/`LINEAR_X`/`STEPPER`/`SCRUB_X`/`WHEEL_Y`...) | `InputSpec::READ_ONLY` | 开放结构体，通过 `NodeProps::input(...)` 一站式声明焦点、开关切换（`TOGGLE`）、横轴绝对映射（`LINEAR_X`）与 `segments` (`1..=16`) |
| `PointerEvent::drag_threshold_px` / `drag_exceeded` / `drag_exceeded_x` / `drag_exceeded_y` | 来自 `InputProfile` | 控件自研指针响应统一读取当前输入档案下发的拖拽死区阈值，避免硬编码像素门槛 |
| `SingleButton` / `SingleButtonConfig` / `RotaryDetent` | `30 / 600 / 2000 ms` | 零堆 `#![no_std]` 单按键消抖三段分类器与正交编码器脉冲分频器 |
| `PointerCaptureMode` (`None`/`LockX`/`LockY`/`Free`/`LinearX`) | `None` | 控制触控滑动竞争仲裁（`LinearX` 把横向拖拽映射为 `SetValue`），`EdgeMask` 支持边缘侧滑返回 |
| `Engine::new_in_place_with_profile` / `set_input_profile` | `HYBRID` | 初始化或运行时热切换板级输入档案（如蓝牙键盘/外接旋钮热插拔） |
| `App::on_focus_lost` / `App::text_target_for_focus` | 默认无操作 / 返回当前焦点键 | 失焦清理临时编辑或预编辑状态；软键盘持焦点时可将输入法归属保持在原文本框 |
