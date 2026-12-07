# 物理动效与转场

:::lead
单一单调毫秒时钟统筹物理弹簧、16 种页面转场与浮层无阻塞退场，动效结束瞬间立即休眠零耗电。
:::

:::specs
模块: 物理动效与页面转场 | 特性门: 默认基础缓动 (`layers` / `page-transitions` 可选) | 默认周期: 16 ms
:::

:::playground motion-transition-lab

## 工作原理

:::cards
@item 分级动效节省算力 | 零浪费调度
控件按压切换只更新属性，图表波形可跳过全树重算直接重绘局部光栅，而整页滑入或缩放则驱动独立图层变换；无需高刷的区域一概静止。
@item 浮层平滑退场不阻断点击 | 流畅手感
弹出窗口在淡出消散的那一瞬间即主动交出遮罩拦截权，用户不必等动画完全播完即可立刻点击底层下一个控件，消除卡顿粘滞感。
:::

:::steps
### 1. 触发状态跃迁或页面切换
界面改变时登记缓动时间曲线、初始目标值或选用 16 种物理转场之一，动画调度表开始向主循环通告下一次唤醒时刻。

### 2. 步进采样与按需脏区合并
每次时钟推进按当前耗时查表计算定点比例，并将动画影响区域与原有脏矩形求并集，仅重绘运动覆盖带。

### 3. 完成注销回归深度休眠
一旦曲线到达终点或节点被卸载移除，对应计时槽位即刻清零释放，引擎恢复纯事件待命唤醒，MCU 停止周期点亮。
:::

## 典型用法

:::tabs
@tab 页面转场动画播放
```rust
model.page_transition.play_styled(
    theme.motion,
    TransitionRole::Page,
    Some(TransitionStyle::new(TransitionKind::SlideLeft, 240, Easing::EaseOutCubic)),
    now,
);

let frame: TransitionFrame = model.page_transition.frame();
frame.apply(ui, K_PAGE_BODY)?;
```
@tab 局部直刷白名单跳过全树测量
```rust
impl App for ScopeApp {
    fn animations(m: &mut Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(K_WAVE, &mut m.wave_anim);
    }
    fn animation_paints_only(key: Key) -> bool { key == K_WAVE }
}
```
@tab 双页实时并发转场（`page-transitions`）
```rust
// 复用 Storage 双槽树/命令缓冲：保持 1x MAX_NODES、零全屏像素帧缓冲，
// 且拖动停在半途时底页与顶页控件内容均可实时更新，顶/底固定栏静止不动。
page! { interactions(m) {
    current_page() => PageToken::from_page_id(m.nav.current() as u8);
    transition() => m.nav.active_transition(|r| PageToken::from_page_id(r as u8));
    build_page(page, out) => Some(build_route(m, page, out));
    deadline(now) => match m.nav.next_wakeup(now) {
        NextWakeup::Now => Some(now),
        NextWakeup::At(t) => Some(t),
        NextWakeup::OnEvent => None,
    };
    timer(now) => { let _ = m.nav.tick(now); Change::Unchanged };
}}
```
@tab 页面 DSL 动效绑定
```rust
page! { page MOTION_PAGE(Key(1)) {
    theme: Theme::DARK;
    Column {
        Custom(K_WAVE) { size: (Fill, Px(80)); }
        Button(K_BTN) {
            text: "弹性按键";
            state pressed { transition: 180ms EaseOutCubic; }
            activated => Msg::Ping;
        }
        Custom(K_CARD) {
            size: (Fill, Px(64));
            layout_motion: LayoutMotion::DEFAULT;
        }
    }
}}

page! { interactions(m) {
    animate(K_WAVE) => &mut m.wave_anim;
    animate_with(|bind| m.sheet.bind_animations(bind));
    paint_only(K_WAVE) => true;
    deadline(now) => m.next_tick(now);
    timer(now) => m.on_sample_tick(now);
}}
```
:::

## 配置速查

| 类型与配置 | 含义 | 适用说明 |
|---|---|---|
| `TransitionKind` (16 种) / `TransitionRole` / `PageTransition` | Slide / Float / Zoom / Pop / Bounce / Shake / Flip 单页转场 | 单页入场/退场与子树挂载 |
| `ActiveTransition` / `DualTransitionStyle` / `NavigationTransition` / `TabTransition` / `PageStage` | 双页条带并发合成转场（`PushLeft/Right/Up/Down`、`CoverLeft/Right`、`CrossFade`） | `page-transitions` 特性；1× 单页节点预算、零全屏缓冲、支持拖动期间双页实时更新与固定 Chrome |
| `SpringConfig` / `SpringDetents` / `SpringCursor` / `AnimatedSeries` | 阻尼弹簧配置、吸附挡位、双缘游标与多曲线平滑数值过渡 | 滚动滑行、抽屉、单色反白条与仪表 |
| `OverlayPresence` | 管理弹窗打开/退场动画周期及半透明遮罩透明度 | 避免退场过程挡住下一次点击 |
| `LIULI_MAX_ANIMATIONS=0` / `motion.reduced` | 全局编译裁剪掉动效状态机或运行时瞬切无动效 | 极低功耗 E-Ink 或极致尺寸 |
