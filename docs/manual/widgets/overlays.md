# 弹层与弹簧抽屉

:::lead
包含轻量确认框与提示条，以及弹性多档上拉抽屉、自适应侧边导航、锚定气泡与滑动消除。
:::

:::specs
分类: 浮层与遮罩 | 模态约束: 单一活跃模态窗口 | 状态: 零堆弹簧状态 | 单色: 锐利外框隔离背景
:::

:::playground wg-overlays

## 视觉表现

:::cards
@item 弹性多档与侧栏断点 | 抽屉自适应
底部抽屉在宽屏自动居中约束宽度，窄屏全宽吸附底边并随开启高度渐变暗化背板遮罩；导航抽屉在视口超越断点宽度后固定展成常驻侧栏。
@item 模态焦点环与无阻断提示 | 焦点安全
独占模态弹窗开启期间把方向键与焦点锁在内部选项中，退场瞬间归还原触发按钮；轻量提示条完全不拦截下方点击操作。
:::

## 交互方式

:::cards
@item 惯性甩动预测与点击消退 | 触摸交互
上拉或下抛顶部手柄松手后，弹簧物理依据当前瞬时速度滑入最近停驻档位；点击蒙版外部或气泡外侧自动派发关闭动作。
@item 返回优先闭环与旋钮调档 | 键盘旋钮
聚焦顶部手柄旋转编码器即可逐级切档；按物理返回键优先收起顶层激活弹层而不误触底层页面回退，单一模态策略禁止多重叠加互斥抢占。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
// Model: sheet: BottomSheet::<3>::new([0, 180, 320], OverlayPolicy::Modal)
model.sheet.view(ui.raw(), [Key(700), Key(701), Key(702)], viewport.width as u16, theme, |panel| {
    ThemedUi::new(panel, theme).title(Key(703), TextRef::Static("高级参数面板"))
})?;

anchored_popover(ui.raw(), Key(720), AnchorSpec::below(Key(10), 4), 220, theme, |p| ...)?;
// 自定义关闭策略：anchored_popover_with_policy(..., OverlayPolicy::Modal, ...)
toast(ui.raw(), Key(730), TextRef::Static("已保存出厂校准"), theme)?;
```
@tab 弹簧与事件
```rust
fn animations(m: &mut Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
    bind(Key(700), &mut m.sheet);
}

let ch = m.sheet.handle_action(Key(700), Key(702), ev, now);
let ch2 = m.sheet.handle_pointer(ev, now); // 当 key == Key(702)
```
@tab 确认与侧栏
```rust
if ui.optional(model.confirm_presence.is_visible()) {
    centered_confirm_dialog_with_presence(
        ui.raw(),
        [Key(740), Key(741), Key(742), Key(743)],
        [TextRef::Static("取消"), TextRef::Static("重启")],
        &model.confirm_presence,
        theme,
    )?;
}
// 另提供：confirm_dialog / centered_confirm_dialog / NavigationDrawer / SwipeDismiss
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `BottomSheet::<DETENTS>` / `SpringDetents` | 弹簧多停驻底部抽屉 | 绑定动画 clock，手柄支持 `LockY` 拖拽与 `Adjust` |
| `NavigationDrawer` / `SwipeDismiss` | 断点侧栏与左滑消除卡片 | 宽于断点自动切换为固定侧栏 |
| `anchored_popover` / `anchored_popover_with_policy` / `AnchorSpec` | 防裁切自动翻转浮窗 | 可配 `Modal` / `LightDismiss` / `Modeless` 策略 |
| `centered_confirm_dialog_with_presence` / `OverlayPresence` / `confirm_dialog` / `centered_confirm_dialog` / `toast` | 居中确认框与无阻提示 | 单活模态防 `NestedModal` 冲突 |
