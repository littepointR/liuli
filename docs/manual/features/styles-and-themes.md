# 样式、主题与波纹

:::lead
集中式主题令牌搭配局部作用域覆盖与部件按需定制，兼顾丰富视觉风格与静态极低内存开销。
:::

:::specs
模块: 主题与表面质感 | 特性门: 局部样式 / 质感表面可选 | 额外槽位: 未覆盖节点 0 消耗
:::

:::playground theme-1bpp-lab

## 工作原理

:::cards
@item 多套主题体系与质感分级 | 视觉语言
内置琉璃、经典、工业三大风格及六套界面预设（含 Mono 单色设计体系），统一托管背景、表面抬升、主强调色与圆角厚度，且能随硬件特性无损退化。
@item 稀疏局部覆盖与墨水涟漪 | 按需定制
多数控件共用全局主题而不占额外节点空间；仅为某颗特殊按钮修改按压底色、圆角或接入扩散水波纹时，才消费有限的自定义样式槽位。
:::

:::steps
### 1. 构建基础与作用域主题
根容器选定深浅极性与主风味预设；任意子树可临时替换密度、字体字号、形状语言或降阶为无阴影平面风。

### 2. 控件部件规则按需合并
若某类控件需统一样式覆写，可通过部件样式袋按控件类别自动分发合并，未命中的兄弟节点保持零开销。

### 3. 运行时校验视觉对比度
内置整数版对比度测量可在开发与设计令牌编译期拦截文字和背景过于接近的配色，确保户外或劣质屏幕可读性。
:::

## 典型用法

:::tabs
@tab 作用域部件定制
```rust
let parts = ComponentParts::DEFAULT
    .with_slider(WidgetPartStyle::new().with_track_color(rgb8(30, 40, 50)).with_knob_radius(7))
    .with_button(WidgetPartStyle::new().with_pressed_bg(rgb8(200, 20, 20)));

let mut ui = ThemedUi::new(root, Theme::DARK);
ui.slider(Key(2), 40)?; // 默认样式，不占 MAX_PART_STYLES 槽位
ui.with_parts(parts, |scoped| {
    scoped.slider(Key(3), 75)?;
    scoped.button(Key(4), TextRef::Static("Apply"), IconKind::Check, ButtonVariant::Primary)
})?;
```
@tab 接入按钮墨水波纹
```rust
use liuli_widgets::{ink_part_style, with_ink_ripple, RIPPLE_PAINTER};

let props = with_ink_ripple(
    NodeProps::new().size(Length::Fill(1), Length::Px(40)),
    theme.accent,
    220,
);
ui.raw().leaf(Key(5), NodeKind::Button, props)?;
```
@tab 页面 DSL 主题与部件
```rust
page! { page STYLED(Key(1)) {
    inputs: Fields;
    // 在预设间按条件切换时，固定页仅保留索引，局部字体/控件默认外观自动应用；
    // 显式指定的属性优先级高于主题默认值，Output 绑定最终覆盖。
    theme: if light { Theme::LIGHT } else { Theme::DARK };
    Column {
        gap: 6;
        Button(Key(2)) { text: "确认"; variant: Primary; activated => Msg::Confirm; }
        Button(Key(3)) {
            text: "定制部件";
            parts: WidgetPartStyle::new().with_icon_painter(MY_ICON_PAINTER);
            activated => Msg::Custom;
        }
        ThemeScope { style: Theme::LIGHT; content: slot! {
            Label(Key(4)) { text: "亮色局部作用域"; }
        }; }
    }
}}
```
:::

## 配置速查

| 关键类型 | 用途 | 裁剪说明 |
|---|---|---|
| `PageTheme` / `PageControl` / `Control` / `LeafProps` | 稳定公开的主题继承、类型安全构建与属性接口（含 `apply_appearance`） | 不依赖 `liuli-widgets` 的第三方库亦可实现完全一致的主题化控件 |
| `ThemePreset` / `SurfaceSpec` / `ResolvedSurface` | 风格预设与表面高度、材质合成规范 | 关闭 `surfaces`/`layers` 后自动退化成实色圆角框 |
| `Material` / `EffectTier` / `ElevationLevel` | 控制实色、毛玻璃透视与阴影层级 | `liuli_themes` 还额外附带 MD1 / MD2 / MD3 / iOS / Fluent / Mono (`liuli_themes::mono` / `DesignSystem::Mono`) |
| `ComponentParts` / `WidgetPart` / `WidgetClass` / `IconPainter` / `WidgetParts` / `PartMap` | 按部件或类别覆写轨道色、图标画法（`with_icon_painter`）、描边与零分配局部几何 | 受 `MAX_PART_STYLES` 限制，未定制节点零开销；`Theme` 颜色通过 `Deref<Target = ColorScheme>` 与标量只读方法保持单源同步 |
| `contrast_ratio_x10` / `Typography` / `Theme::min_control_height_measured` / `row_height_measured` / `font_min_line_height` / `Shape` / `InteractionStyle` | 对比度测量（`10..=210`）、字体度量控件/行高计算、`Small12..=Display28` 基准、平滑超椭圆圆角（`with_smooth_corners`）、邻近照明半径与双影参数 | 与 Figma 设计令牌离线校检规则一致；`Theme::with_reduced_motion` 独立保护无障碍降动效 |
