# 样式、主题与波纹

:::lead
主题给同类控件提供默认样式，页面只写例外。两处都先选控件和部件，再设属性；同一份部件样式可以给不同控件使用。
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
部件不会变成子节点。相同的部件样式在场景里共用一个槽位；只有合并结果不同，才需要另一个槽位。
:::

:::steps
### 1. 构建基础与作用域主题
根容器选定深浅极性与主风味预设；任意子树可临时替换密度、字体字号、形状语言或降阶为无阴影平面风。

### 2. 控件部件规则按需合并
例如给主题中的滑块设好手柄样式，页面里的每个滑块都会继承它。某个实例只改按下态描边时，手柄的尺寸、填充和其他状态仍取自主题。

### 3. 运行时校验视觉对比度
内置整数版对比度测量可在开发与设计令牌编译期拦截文字和背景过于接近的配色，确保户外或劣质屏幕可读性。
:::

## 典型用法

:::tabs
@tab 作用域部件定制
```rust
let parts = Theme::DARK.parts
    .merge(Slider::parts()
        .track(PartStyle::new().solid(rgb8(30, 40, 50)))
        .knob(PartStyle::new().diameter(14)))
    .merge(Button::parts().background(PartStyle::new()
        .on(VisualState::PRESSED, PartStyle::new().solid(rgb8(200, 20, 20)))));

let mut ui = ThemedUi::new(root, Theme::DARK);
ui.slider(Key(2), 40)?; // 默认样式，不占 MAX_PART_STYLES 槽位
ui.with_theme(Theme { parts, ..ui.theme() }, |scoped| {
    scoped.slider(Key(3), 75)?;
    scoped.button(Key(4), TextRef::Static("Apply"), IconKind::Check, ButtonVariant::Primary)
})?;
```
@tab 接入按钮墨水波纹
```rust
use liuli_widgets::with_ink_ripple;

let props = with_ink_ripple(
    NodeProps::new().size(Length::Fill(1), Length::Px(40)),
    theme.accent,
    220,
);
ui.raw().leaf(Key(5), NodeKind::Button, props)?;
```
`with_ink_ripple` 同时设置波纹颜色和按下动画。已有动画的按钮可以直接写 `parts: ink_part_style();`；要和其他部件组合，则写 `Button::parts().paint_with(&RIPPLE_PAINTER).icon(ICON_STYLE)`。这两个入口都在 `liuli_widgets` 中。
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
            parts: Button::parts().icon(PartStyle::new().painter(MY_ICON_PAINTER));
            activated => Msg::Custom;
        }
        ThemeScope { style: Theme::LIGHT; content: slot! {
            Label(Key(4)) { text: "亮色局部作用域"; }
        }; }
    }
}}
```
:::

### 选择要填充的部件

| 控件 | `Background` 底板 | `Track` 完整量程 | `Indicator` 当前值 | `Knob` 手柄 |
|---|---|---|---|---|
| `Button` | 按钮外形之内、图标和文字之下 | — | — | — |
| `Slider` 直线 | 整个控件底面 | 整条槽 | 到当前值的线段 | 可拖动的滑块 |
| `Slider` 圆弧 | 圆盘底面 | 整条弧 | 到当前值的弧段 | 弧上的可拖动圆点 |
| `ProgressBar` | 轨道下面的底板 | 满量程的槽 | 已完成的部分 | — |
| `Gauge` | 表盘底面 | 满量程的弧 | 已点亮的弧段 | —（指针只读） |

`parts:` 先选控件和部件，再写属性。`solid(color)` 适用于纯色；启用 `liuli/surfaces` 后可用 `fill(&色表)` 传入渐变或透明填充。不写填充表示继承；显式透明让底下的颜色透出来，描边仍然独立。

```rust
use liuli::prelude::*;
use liuli_widgets::{Theme, rgb8};

const PLATE: PartFill = PartFill::vertical(&[(0, rgb8(52, 60, 72)), (255, rgb8(12, 16, 24))]);
const SCALE: ScaleParts = ScaleParts::new()
    .background(PartStyle::new().fill(&PLATE))
    .track(PartStyle::new().fill(&PartFill::SPECTRUM))
    .indicator(PartStyle::new().fill(&PartFill::Transparent));
const HANDLE: PartStyle = PartStyle::new().solid(rgb8(255, 255, 255))
    .diameter(12).border(rgb8(30, 36, 40), 2)
    .on(VisualState::PRESSED, PartStyle::new().solid(rgb8(255, 190, 56)))
    .on(VisualState::DISABLED, PartStyle::new().solid(rgb8(120, 128, 136)));
const HUE: Parts<Slider> = Slider::parts().with(SCALE).knob(HANDLE);
const NIGHT: Theme = Theme {
    parts: Theme::DARK.parts.merge(HUE).merge(Gauge::parts().with(SCALE)),
    ..Theme::DARK
};
```

把 `parts: HUE;` 用在直线或圆弧 `Slider` 上，彩虹都会沿量程从小到大展开。自定义色表可用 `PartFill::along_track`，位置必须从 0 严格递增到 255。若只想点亮当前值之前的光谱，把渐变设在 `Indicator` 上；它仍按完整量程取色。`horizontal` 和 `vertical` 则固定从左到右、从上到下。单色主题使用单色画法，不靠色相区分数值。

页面写 `theme: NIGHT;` 即可使用主题默认值。单个滑块写 `parts: Slider::parts().knob(PartStyle::new().border(rgb8(0, 0, 0), 1));` 只替换描边，保留尺寸与各状态的填充。`Gauge::parts()` 没有 `knob`，不能把滑块样式直接交给仪表；两者可共用 `SCALE`。

`.on` 只改变绘制属性，不改变命中和布局尺寸。多个状态同时生效时，按禁用、按下、编辑、悬停、可见焦点、选中、普通的优先级逐属性取值。容量规划器用 `MAX_PART_STATES` 记录单个节点最多用到几组「部件、状态」，没有状态规则的产品可将它规划为零。

固定预设可以把默认样式留在 Flash。例如 `const BASE: ComponentParts = ComponentParts::from_defaults(&[Slider::parts().knob(HANDLE).declaration()]);`。每种控件在表中声明一次。派生主题仍写 `BASE.merge(Slider::parts().track(TRACK))`，只为这个滑块类别保留一个覆盖槽，手柄继续继承。`MAX_THEME_OVERRIDES` 按单个主题覆盖的控件类别数规划，页面节点自己的 `parts:` 不占主题覆盖槽。

## 配置速查

| 关键类型 | 用途 | 裁剪说明 |
|---|---|---|
| `PageTheme` / `PageControl` / `Control` / `LeafProps` | 稳定公开的主题继承、类型安全构建与属性接口（含 `apply_appearance`） | 不依赖 `liuli-widgets` 的第三方库亦可实现完全一致的主题化控件 |
| `ThemePreset` / `SurfaceSpec` / `ResolvedSurface` / `Card` / `SurfaceColumn` | 风格预设、表面高度材质规范与主题化表面容器（默认 `SurfaceSpec::CARD`，可选覆写 `surface:`） | 关闭 `surfaces`/`layers` 后自动退化成实色圆角框 |
| `Material` / `EffectTier` / `ElevationLevel` | 控制实色、毛玻璃透视与阴影层级 | `liuli_themes` 还额外附带 MD1 / MD2 / MD3 / iOS / Fluent / Mono (`liuli_themes::mono` / `DesignSystem::Mono`) |
| `ComponentParts` / `WidgetPart` / `WidgetClass` / `IconPainter` / `WidgetParts` / `PartMap` | 按部件或类别覆写轨道色、图标画法（`PartStyle::painter`）、描边与零分配局部几何 | 受 `MAX_PART_STYLES` 限制，未定制节点零开销；`Theme` 颜色通过 `Deref<Target = ColorScheme>` 与标量只读方法保持单源同步 |
| `contrast_ratio_x10` / `Typography` / `Theme::min_control_height_measured` / `row_height_measured` / `font_min_line_height` / `Shape` / `InteractionStyle` | 对比度测量（`10..=210`）、字体度量控件/行高计算、`Small12..=Display28` 基准、平滑超椭圆圆角（`with_smooth_corners`）、邻近照明半径与双影参数 | 与 Figma 设计令牌离线校检规则一致；`Theme::with_reduced_motion` 独立保护无障碍降动效 |
