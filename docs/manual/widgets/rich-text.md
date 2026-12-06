# 富文本混排

:::lead
单块容器内基线对齐混排多字号、矢量图标、圆角徽章、删除线与点击链接，零堆完成折行。
:::

:::specs
分类: 文本与标识 | 节点: 1 (自绘节点) | 状态: 静态或栈切片 (零堆) | 单色: 描边徽章配反色文字
:::

:::playground wg-richtext

## 视觉表现

:::cards
@item 片段装饰与截断 | 排版能力
支持自由组合文本颜色、粗体、下划线、删除线、图标与胶囊底框，按词折行可跨越样式片段。支持 LF、CR 和 CRLF 换行，超过最大行数可显示省略号。
@item 1bpp 单色反差保证 | 二值策略
启用单色模式后，所有彩色徽章改为锐利外描边并在内部自动反相计算文字颜色，彻底避免单色屏文字糊成黑块。
:::

## 交互方式

:::cards
@item 片段级超链接命中 | 触摸交互
在同一链接按下并释放即可打开。手指移出链接、滑动达到输入配置的拖动阈值、父容器接管滚动或输入取消，都会撤销本次点击。
@item 变长测量协同 | 自适应高度
建树之前即可离线测算真实多行包围盒宽高，适应不同语种长度膨胀；文本变化时递增修订版本号即可自动触发局部刷新。
:::

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

`RichText` 省略 `height:`（或 `height: 0`）表示按内容测量。默认的 `widget-behaviors` 提供测量函数；关闭它时，传入显式像素高度，或在应用中实现 `measure_custom`。

:::tabs
@tab 页面 DSL
```rust
const TEXT_OPTIONS: RichTextOptions = RichTextOptions::DEFAULT
    .with_max_lines(2, true)
    .with_align(TextAlign::Center);

page! { page STATUS_TEXT(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 1. 原生 Label：支持 "{field:>3}" 局部订阅、自适应字号、省略与渐变着色
        Label(Key(299)) {
            text: "负载 {load:>3}%";
            font: FontId::Body16;
            max_lines: 1;
            ellipsis: EllipsisMode::End;
            fg: if overload { theme.danger } else { theme.text };
        }
        // 2. 富文本（含超链接点击）：通过 input: 声明 InputSpec::TAP
        RichText(Key(300)) {
            width: Fill; height: 44; input: InputSpec::TAP;
        }
        // 3. 溢出跑马灯标签
        MarqueeLabel(Key(301)) {
            props: theme.caption().text(TextRef::Static(model.notice));
            marquee: &model.marquee;
        }
    }
}}

// impl App 内接入链接交互缓存（无需重复构建 spans/fonts）与跑马灯时钟：
page! { interactions(m) {
    pointer(Key(300), ev) => (m.rich_link.on_pointer(ev) == Some(1)).then_some(Msg::OpenDetails);
    paint(Key(300), p, c) => m.rich_link.paint_with(&build_spans(m.theme), TEXT_OPTIONS, p, c);
    paint(Key(301), p, c) => paint_marquee_label(&m.marquee, p, c.state, c);
    animate(Key(301)) => &mut m.marquee;
}}
```
@tab 链接交互与缓存
```rust
fn build_spans(theme: Theme) -> [TextSpan<'static>; 5] {
    [
        TextSpan::icon(IconKind::Info, theme.accent),
        TextSpan::new(" 设备运行 "),
        TextSpan::badge("正常", theme.background, theme.success),
        TextSpan::new(" · 点击 "),
        TextSpan::new("查看详情").with_underline(true).with_link(1),
    ]
}

// 方式 A：RichTextInteraction<LINKS>（推荐）——绘制时缓存全部链接区域并实现 WidgetParts
// Model: rich_link: RichTextInteraction::new()
// paint 时调用 m.rich_link.paint_with(&spans, TEXT_OPTIONS, props, canvas)
// on_pointer 时只需 m.rich_link.on_pointer(ev)

// 方式 B：无缓存时使用 RichTextLinkPress + 相同字体/选项重算命中：
if let Some(link) = m.link_press.on_pointer(
    Some(&m.fonts), &build_spans(m.theme), m.theme.font(), TEXT_OPTIONS, ev,
) {
    m.open_link(link);
}
```
@tab 跑马灯与 Rust 构建器
```rust
RichText::new(Length::Fill(1))
    .height(44)
    .input(InputSpec::TAP)
    .show(ui.raw(), Key(300), theme)?;

let mut marquee = Marquee::new().with_mode(MarqueeMode::OnFocus).with_pause_ms(600);
marquee.set_focused(true, now);
marquee_label(ui.raw(), Key(301), theme.caption().text(long_text), &marquee)?;
```
:::

真实工程实例：[Widget Demo 富文本交互页](../../../apps/widget-demo/src/showcase/overview.rs) · [文档实验台富文本源码](../../../apps/manual-demo/src/lib.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 `Label` 与文本排版属性**：支持 `text`（`"{field:>3}"` 订阅及 `{{`/`}}` 字面转义）、`font`、`text_align`、`wrap`（`WrapMode`）、`ellipsis`（`EllipsisMode`）、`max_lines`、`fit_font`（单行自动降字号防裁切）、`line_spacing`、`letter_spacing`、`underline`、`strikethrough`、`text_gamma`、`subpixel`；单行且不含结构改变时自动走局部属性提交。
- **富文本输入权限与零重建命中**：`RichText` 默认 `InputSpec::READ_ONLY`；带 `with_link(id)` 超链接时需指定 `.input(InputSpec::TAP)` / `input: InputSpec::TAP;`（附加 `.with_focusable(true)` 后可同时响应按键/旋钮 `Activate`）。推荐在模型中持有 `RichTextInteraction<LINKS>`，在绘制阶段同步缓存全部分段链接矩形并在指针回调中直接命中，无需重复构造 `TextSpan` 与 `FontSet`。
- **跑马灯休眠守则**：`marquee_label` 强制锁定 `max_lines = 1`；文本未溢出视口或处于静止/减弱动效模式时不会安排定时器，保持零唤醒功耗。

### 页面 DSL 语法

```rust
Label(KEY) {
    text: "{level:>3}%"; font: FontId::Body16; max_lines: 1;
    ellipsis: EllipsisMode::End; wrap: WrapMode::Word; fit_font: true;
}
RichText(Key(300)) { width: Fill; height: 44; }
RichText(Key(300)) { width: Fill; height: 44; input: InputSpec::TAP; }
MarqueeLabel(Key(301)) { props: caption_props; marquee: &m.marquee; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `TextSpan` | 富文本片段构造与样式链 | `new`/`badge`/`icon`；`with_font`/`with_color`/`with_bold`/`with_underline`/`with_strikethrough`/`with_bg`/`with_border`/`with_icon`/`with_link` |
| `RichTextOptions` | 折行、对齐与省略号策略 | `with_max_lines` / `with_line_gap` / `with_align` / `with_wrap` / `with_rtl`（单色自动继承） |
| `RichText` | 挂载纯展示文本或通过 `.input(...)` 指定输入角色（`.height(h)` 可选，默认 0 按内容测量） | 触摸链接使用 `InputSpec::TAP`。加上 `.with_focusable(true)` 可同时接收键盘或旋钮的 `Activate`；应用选择默认链接。整块确认可用 `InputSpec::TRIGGER` |
| `RichTextLinkPress::on_pointer` | 接收按下、移动、释放及取消，在同一链接完成点击时返回编号 | 每个控件保存独立状态，按事件携带的方向和实际尺寸命中当前排版 |
| `RichTextInteraction` | 绘制时缓存所有链接矩形并在点击时直接命中（支持 `WidgetParts`） | 无需在指针回调中重建 `TextSpan` 与 `FontSet` |
| `paint_rich_text` / `paint_rich_text_with` | 片段绘制 | 动态变化时调 `ui.set_custom_rev` 触发增量脏区 |
| `measure_rich_text` / `hit_test_rich_text` | 包围盒预测量与链接点击坐标命中（传入控件实际宽高） | `Option<&dyn TextMeasurer>` 传入与绘制相同的字体、字号和排版选项 |
| `Marquee` / `MarqueeMode` / `marquee_label` / `paint_marquee_label` | 聚焦或常驻跑马灯动画标签 | 空闲与未溢出时零唤醒休眠，聚焦停顿后往返平移 |
