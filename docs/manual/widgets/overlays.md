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

anchored_popover(ui.raw(), Key(720), AnchorSpec::new(Key(10), AnchorPlacement::BottomStart), 220, theme, |p| ...)?;
// 自定义关闭策略：anchored_popover_with_policy(..., OverlayPolicy::Modal, ...)
if let Some(txt) = model.toast.current() {
    ui.raw().overlay(
        Key(731),
        OverlayPolicy::Modeless,
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1))
            .stack_align(StackAlign::BottomCenter)
            .padding(EdgeInsets::all(8)),
        |ov| {
            toast(ov, Key(730), txt, theme)?;
            model.toast.presence().apply_toast(ov, Key(730))
        },
    )?;
}
```
@tab 弹簧与事件
```rust
fn animations(m: &mut Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
    bind(Key(700), &mut m.sheet);
    bind(Key(741), &mut m.overlay_slot);
    bind(Key(730), &mut m.toast);
}

let ch = m.sheet.handle_action(Key(700), Key(702), action, now);
let ch2 = m.sheet.handle_pointer(pointer_ev, now); // 当 key == Key(702)
if let Some(outcome) = DLG_KEYS.resolve(action) {
    // DialogOutcome::Confirm / DialogOutcome::Cancel
}
```
@tab 确认与侧栏
```rust
const DLG_KEYS: DialogKeys = DialogKeys::from_base(Key(740));
if let Some(modal) = model.overlay_slot.rendered() {
    dialog_with_presence(
        ui.raw(),
        DLG_KEYS,
        DialogSpec::confirm("重启", "取消")
            .with_title("恢复设置")
            .destructive(true),
        model.overlay_slot.presence(),
        theme,
    )?;
}
// 另提供：dialog / dialog_component / NavigationDrawer / SwipeDismiss
```
:::

### 分栏内的导航抽屉

全屏导航可以给 `NavigationDrawer::view` 的宽度参数传 `0`。放在侧窗或分栏时，传入抽屉最外层节点（`keys[0]`）获得的宽度。该节点填满分配的空间，因此侧窗伸缩时，宽度可以跨过断点，而整个屏幕的尺寸保持相同。将这段观察逻辑放在 `App` 实现中，并在 `view` 中把 `m.drawer_width` 传给抽屉。

```rust
const ADAPTIVE_LAYOUT: bool = true;

fn resolve_layout(m: &mut Model, cx: &mut LayoutContext<'_>) -> bool {
    let Some(rect) = cx.current_rect(DRAWER_ROOT) else { return false };
    let width = rect.w.clamp(1, u32::from(u16::MAX)) as u16;
    let changed = m.drawer_width != width;
    m.drawer_width = width;
    changed
}
```

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `BottomSheet::<DETENTS>` / `SpringDetents` / `apply_modal_backdrop_scale` | 弹簧多停驻底部抽屉与背景缩放 | 支持 `from_permille` / `with_max_width` / `with_backdrop_scale` / `apply_backdrop_scale`，手柄支持 `LockY` 拖拽与 `Adjust` |
| `NavigationDrawer` / `DrawerSide` / `SwipeDismiss` / `SwipeDirection` / `SwipeMode` / `SwipeBack` | 断点侧栏、滑动消除/露卡与边缘滑返控制器 | 宽于断点自动切换为固定侧栏；`SwipeBack` 支持 LTR/RTL 边缘抢占、比例阈值与未达标弹簧回弹 |
| `anchored_popover` / `anchored_popover_with_policy` / `AnchorSpec` | 防裁切自动翻转浮窗 | 可配 `Modal` / `LightDismiss` / `Modeless` 策略 |
| `dialog` / `dialog_with_presence` / `dialog_component` / `DialogSpec` / `DialogKeys` / `DialogOutcome` | 统一居中对话框（标题/正文/危险确认）与动作解码 | 自动夹紧至视口，声明式树使用 `dialog_component` |
| `OverlayPresence` / `OverlaySlot::<K>` / `ToastController` / `toast` | 互斥模态排队切换与定时自动消失提示 | `OverlaySlot` 在退出过渡完成后再激活下一个模态，防 `NestedModal` |
