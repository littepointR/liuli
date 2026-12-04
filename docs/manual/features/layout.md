# 多屏自适应布局

:::lead
纯整数弹性盒、网格与流式容器搭配四档视口感知，一套声明兼容微屏、圆表、竖屏与宽屏终端。
:::

:::specs
模块: 核心布局 | 特性门: 默认 (可选高级锚定) | 动态堆: 0 B | 支持形状: 方屏 · 圆形表盘
:::

:::playground layout-playground

## 工作原理

:::cards
@item 五类无浮点容器与轨道网格 | 排列规则
支持竖排、横排、自动折行、等分网格、轨道网格与层叠定位，全流程采用 32 位定点数计算宽高与留白，无需软件浮点开销；轨道网格还支持跨行跨列与按容器宽度切换断点。
@item 视口感知与圆形安全边界 | 响应式适配
引擎按分辨率自动划分为微屏、紧凑、常规与宽屏四档，并在圆形屏幕中自动依据行坐标计算弦长安全内缩，防止边角文字被表壳裁切。
:::

:::steps
### 1. 自底向上测量内容尺寸
每层节点先测量文字、图标与最小子项宽高，确定固定像素、按内容收缩或剩余空间按权重切分的基准值。

### 2. 两阶段自适应协商
开启自适应回调时，界面可读取父容器实际分配像素并在宽窄切换后触发轻量重排，实现单双栏、换行与精简标签切换。

### 3. 浮层智能翻转与防溢出
弹出面板附着在目标控件旁侧时，若贴近屏幕边缘则自动向对侧翻转或夹紧，保证任何分辨率下完整可见。
:::

## 典型用法

:::tabs
@tab 响应式单双栏切换
```rust
impl App for MyApp {
    const ADAPTIVE_LAYOUT: bool = true;

    fn resolve_layout(m: &mut Model, layout: &mut LayoutContext<'_>) -> bool {
        if let Some(rect) = layout.current_rect(K_HOST) {
            let narrow = rect.w < 260;
            if m.narrow != narrow {
                m.narrow = narrow;
                return true;
            }
        }
        false
    }
}
```
@tab 圆形安全内缩与边缘翻转浮层
```rust
// 240x240 圆形屏幕按当前行 Y 坐标自动算安全左右边距
let pad_x = ViewportClass::polar_safe_inset_x(240, row_y, 28, 6);

// 锚定浮层自动按屏幕边界执行 flip / clamp
ui.overlay(K_POP, OverlayPolicy::LightDismiss, props, |ov| ...)?;
ui.set_anchor(K_POP, AnchorSpec::new(K_TRIGGER, AnchorPlacement::BottomStart))?;
```
@tab 轨道网格与响应式断点
```rust
// 需启用 Cargo 特性: liuli = { features = ["responsive-grid"] }
const WIDE_COLS: &[GridTrack] = &[GridTrack::Px(96), GridTrack::Fr(1), GridTrack::Content];
const WIDE_ROWS: &[GridTrack] = &[GridTrack::Content, GridTrack::Content];
const NARROW_COLS: &[GridTrack] = &[GridTrack::Fr(1)];
const NARROW_ROWS: &[GridTrack] = &[GridTrack::Content, GridTrack::Content, GridTrack::Content];
const BREAKPOINTS: &[GridBreakpoint] = &[
    GridBreakpoint::new(0, GridTemplate::new(NARROW_COLS, NARROW_ROWS)),
    GridBreakpoint::new(480, GridTemplate::new(WIDE_COLS, WIDE_ROWS)),
];

ui.responsive_grid(K_GRID, BREAKPOINTS, NodeProps::new().width(Length::Fill(1)).gap(8), |g| {
    g.cell(GridCell::new(0, 0).row_span(2), |c| c.custom(K_AVATAR, NodeProps::new()))?;
    g.cell(GridCell::new(1, 0).col_span(2), |c| c.label(K_NAME, Props::new()))
})?;
```
:::

## 配置速查

| 能力 / 类型 | 作用说明 | 注意事项 |
|---|---|---|
| `ViewportClass` (`Micro` / `Compact` / `Regular` / `Wide`) | 根据屏宽划分四档密度与排布层级 | `128x64` 自动归为 `Micro` |
| `ViewportClass::polar_safe_inset_x` | 计算圆形表面每行安全水平边距 | 传入表盘直径、当前行坐标与行高 |
| `ADAPTIVE_LAYOUT` / `resolve_layout` | 支持按实际布局宽度重调结构 | 被观测容器严禁使用 `Length::Content`，防 `UnstableViewport` 震荡 |
| `grid_tracks` / `responsive_grid` / `GridTrack` / `GridCell` / `GridBreakpoint` | 支持 `Px`/`Content`/`Fr` 轨道、跨行列与容器宽断点切换 | 分别由 `grid-tracks` 与 `responsive-grid` 特性门控（轨道上限 `MAX_GRID_TRACKS`） |
| `ui.custom_container` / `MAX_CUSTOM_CHILDREN` | 自定义子控件排布输出 | 单个自定义容器默认最多容纳 `16` 个子项 |
