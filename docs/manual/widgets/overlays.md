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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const DLG_KEYS: DialogKeys = DialogKeys::from_base(Key(740));

page! { page WORKSPACE(Key(1)) {
    theme: Theme::DARK;
    Column {
        // 1. 响应式自适应侧栏（传 0 读取视口总宽，分栏内可传 0 或由 resolve_layout 动态观测容器宽）
        NavigationDrawer {
            controller: &model.drawer; keys: [Key(760), Key(761), Key(762), Key(763)];
            items: DRAWER_ITEMS; viewport_width: model.drawer_width; content: slot! {
                Column(Key(10)) {
                    // 挂载正文内容并附加左缘滑动返回手势
                    apply: model.swipe_back.attach(true);
                    Button(Key(11)) { text: "更多选项"; activated => Msg::OpenPopover; }
                }
            };
        }

        // 2. 响应式多停驻弹簧底部抽屉（自动按视口百分比折算吸附高度）
        BottomSheet { controller: &model.sheet; keys: [Key(700), Key(701), Key(702)]; content: slot! {
            Label(Key(703)) { width: Fill; text: "高级参数面板"; font: FontId::Title20; }
        }; }

        // 3. 锚定防裁切气泡与模态背景缩放（surfaces 特性）
        if model.pop_open {
            AnchoredPopover {
                portal_key: Key(720);
                anchor: AnchorSpec::new(Key(11), AnchorPlacement::BottomStart);
                max_width: 220;
                content: slot! { Label { text: "边缘自动翻转提示"; } };
            }
        }

        // 4. 退场动画托管模态确认框与自动消失 Toast（Modal + apply）
        if model.overlay_slot.is_mounted() {
            Dialog {
                keys: DLG_KEYS;
                title: "恢复设置";
                confirm: "重启";
                cancel: "取消";
                destructive: true;
                presence: model.overlay_slot.presence();
            } => |ev| DLG_KEYS.resolve(ev).map(|o| match o {
                DialogOutcome::Confirm => Msg::Reset,
                DialogOutcome::Cancel => Msg::CloseDlg,
            });
        }
        if model.toast.current().is_some() {
            Modal(Key(731)) {
                width: Fill; height: Fill;
                stack_align: StackAlign::BottomCenter; padding: 8;
                overlay_policy: model.toast.presence().policy(OverlayPolicy::LightDismiss);
                Button(Key(730)) {
                    text: model.toast.current().unwrap_or_default();
                    apply: model.toast.presence().apply_toast();
                    activated => Msg::HideToast;
                }
            }
        }
    }
}}

page! { interactions(m) {
    animate(Key(700)) => &mut m.sheet;
    animate(Key(741)) => &mut m.overlay_slot;
    animate(Key(730)) => &mut m.toast;
    pointer(Key(702), ev) => Some(Msg::SheetPointer(ev));
}}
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
@tab Rust 构建器与确认弹窗
```rust
// Model: sheet: BottomSheet::<3>::new([0, 180, 320], OverlayPolicy::Modal)
// 或按百分比相对视口自适应挡位：BottomSheet::<3>::new([0, 180, 320], OverlayPolicy::Modal).with_relative_detents([0, 45, 85], 120, 360)
model.sheet.view_responsive(ui.raw(), [Key(700), Key(701), Key(702)], theme, |panel| {
    ThemedUi::new(panel, theme).title(Key(703), TextRef::Static("高级参数面板"))
})?;

AnchoredPopover::new(AnchorSpec::new(Key(10), AnchorPlacement::BottomStart), 220)
    .show(ui.raw(), Key(720), theme, |p| ...)?;
// 自定义关闭策略：.policy(OverlayPolicy::Modal)
if let Some(modal) = model.overlay_slot.rendered() {
    Dialog::confirm("重启", "取消")
        .title("恢复设置")
        .destructive(true)
        .presence(model.overlay_slot.presence())
        .show(ui.raw(), DLG_KEYS, theme)?;
}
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
// 另提供：Dialog::component / SwipeDismiss / apply_modal_backdrop_scale
```
:::

### 分栏内的导航抽屉

全屏导航可以给 `NavigationDrawer::view` 的宽度参数传 `0`（或使用 `NavigationDrawer::responsive_width` 判断是否进入固定侧栏模式）。放在侧窗或分栏时，传入抽屉最外层节点（`keys[0]`）获得的宽度。该节点填满分配的空间，因此侧窗伸缩时，宽度可以跨过断点，而整个屏幕的尺寸保持相同。将这段观察逻辑放在 `App` 实现或 `interactions { layout(cx) => ...; }` 中，并在页面中把 `m.drawer_width` 传给抽屉。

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

真实工程实例：[单色抽屉、Toast 与侧栏](../../../apps/mono-demo/src/pages.rs) · [Widget Demo 底部抽屉](../../../apps/widget-demo/src/showcase.rs) · [Alarms 对话框组件](../../../apps/alarms/src/lib.rs)

## 接口速查

### 特殊属性与语义约束

- **单一独占模态守则 (`BuildError::NestedModal`)**：同一帧内至多存在一个 `OverlayPolicy::Modal` 节点；从前一个模态弹窗无缝切换到另一个时，必须经由 `OverlaySlot<K>` 等前一个退出过渡完成并卸载后再激活下一个，或降级为 `OverlayPolicy::LightDismiss` / `Modeless`。
- **响应式抽屉与背景缩放**：`BottomSheet::view_responsive([ov, panel, handle], theme, slot)` 自动按视口宽高计算居中约束与窄屏吸附（也可配合 `.with_relative_detents(pct, min_px, max_px)` 按屏高比例缩放挡位）；`apply_modal_backdrop_scale` 受 `interactive-overlays` 与 `surfaces` 双特性门控，可将背后内容随抽屉开启百分比平滑微缩。
- **Toast 与边缘滑返挂接**：在 DSL 中使用 `Modal` 容器搭配 `apply: m.toast.apply_toast();` 或在任意内容容器上挂接 `apply: m.swipe_back.attach(interactive);`，无需手写底层 `Children` 修饰序列。

### 页面 DSL 语法

```rust
Modal(K_MODAL) { overlay_policy: OverlayPolicy::LightDismiss; dismissed => Msg::Close; ... }

Dialog { keys: DLG_KEYS; title: "恢复设置"; confirm: "重启"; cancel: "取消"; }
Dialog { keys: DLG_KEYS; title: "恢复设置"; confirm: "重启"; cancel: "取消"; presence: p; }
Toast(K_TOAST) { text: txt; }
AnchoredPopover {
    portal_key: K_POP; anchor: spec; max_width: 220; content: slot! { ... };
}
AnchoredPopover {
    portal_key: K_POP; policy: OverlayPolicy::Modal; anchor: spec; max_width: 220; content: slot! { ... };
}
Column(K_BODY) {
    apply: liuli_widgets::apply_modal_backdrop_scale(perm, 920);
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `BottomSheet::<DETENTS>` / `SpringDetents` / `apply_modal_backdrop_scale` | 弹簧多停驻底部抽屉与背景缩放 | 支持 `from_permille` / `with_relative_detents` / `with_max_width` / `with_backdrop_scale` / `apply_backdrop_scale` / `view_responsive`，手柄支持 `LockY` 拖拽与 `Adjust` |
| `NavigationDrawer` / `DrawerSide` / `SwipeDismiss` / `SwipeDirection` / `SwipeMode` / `SwipeBack` | 断点侧栏、滑动消除/露卡与边缘滑返控制器 | `responsive_width` 宽于断点自动切换为固定侧栏；`SwipeBack` 支持 LTR/RTL 边缘抢占、比例阈值与未达标弹簧回弹 |
| `AnchoredPopover` / `AnchorSpec` | 防裁切自动翻转浮窗 | 默认 `LightDismiss`，可通过 `.policy(...)` / `policy:` 指定 `Modal` / `Modeless` |
| `Dialog` / `Dialog::component` / `DialogKeys` / `DialogOutcome` | 统一居中对话框（标题/正文/危险确认/可选退场 `presence`）与动作解码 | 自动夹紧至视口，声明式树使用 `Dialog::component` |
| `OverlayPresence` / `OverlaySlot::<K>` / `ToastController` / `toast` | 互斥模态排队切换与定时自动消失提示 | `OverlaySlot` 在退出过渡完成后再激活下一个模态，防 `NestedModal` |
