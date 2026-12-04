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

:::tabs
@tab 声明挂载
```rust
rich_text_with_input(
    ui.raw(), Key(300), Length::Fill(1), 44, InputSpec::TAP, theme,
)?;
```
@tab 事件响应
```rust
const TEXT_OPTIONS: RichTextOptions = RichTextOptions::DEFAULT
    .with_max_lines(2, true)
    .with_align(TextAlign::Center);

// 在 Model 中为这个控件保存 link_press: RichTextLinkPress，初值为 Default::default()。
fn on_pointer(_: &Model, key: Key, ev: PointerEvent) -> Option<Msg> {
    (key == Key(300)).then_some(Msg::LinkPointer(ev))
}

// 在 update 的 Msg::LinkPointer(ev) 分支调用。spans、fonts 和字号与绘制保持一致。
let spans = build_spans(m.theme);
if let Some(link) = m.link_press.on_pointer(
    Some(&m.fonts), &spans, m.theme.font(), TEXT_OPTIONS, ev,
) {
    m.open_link(link);
}
```
@tab 绘制回调
```rust
fn build_spans(theme: Theme) -> [TextSpan<'static>; 5] {
    [
        TextSpan::icon(IconKind::Info, theme.accent),
        TextSpan::new(" 设备运行 "),
        TextSpan::badge("正常", theme.background, theme.success),
        TextSpan::new(" · 点击 "),
        TextSpan::new("查看详情").with_underline(true).with_link(101),
    ]
}

// 在 paint_model 中调用。
paint_rich_text_with(&build_spans(m.theme), TEXT_OPTIONS, props, canvas)?;
```
@tab 聚焦跑马灯
```rust
let mut marquee = Marquee::new().with_mode(MarqueeMode::OnFocus).with_pause_ms(600);
marquee.set_focused(true, now);
marquee_label(ui.raw(), Key(301), theme.caption().text(long_text), &marquee)?;
// paint_model 中调用:
paint_marquee_label(&marquee, props, state, canvas)?;
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `TextSpan` | 富文本片段构造与样式链 | `new`/`badge`/`icon`；`with_font`/`with_color`/`with_bold`/`with_underline`/`with_strikethrough`/`with_bg`/`with_border`/`with_link` |
| `RichTextOptions` | 折行、对齐与省略号策略 | `with_max_lines` / `with_align` / `with_wrap`（单色自动继承） |
| `rich_text` / `rich_text_with_input` | 挂载纯展示文本或显式指定输入角色 | 触摸链接使用 `InputSpec::TAP`。加上 `.with_focusable(true)` 可同时接收键盘或旋钮的 `Activate`；应用选择默认链接。整块确认可用 `InputSpec::TRIGGER` |
| `RichTextLinkPress::on_pointer` | 接收按下、移动、释放及取消，在同一链接完成点击时返回编号 | 每个控件保存独立状态，按事件携带的方向和实际尺寸命中当前排版 |
| `RichTextInteraction` | 绘制时缓存所有链接矩形并在点击时直接命中（支持 `WidgetParts`） | 无需在指针回调中重建 `TextSpan` 与 `FontSet` |
| `paint_rich_text` / `paint_rich_text_with` | 片段绘制 | 动态变化时调 `ui.set_custom_rev` 触发增量脏区 |
| `measure_rich_text` / `hit_test_rich_text` | 包围盒预测量与链接点击坐标命中（传入控件实际宽高） | `Option<&dyn TextMeasurer>` 传入与绘制相同的字体、字号和排版选项 |
| `Marquee` / `MarqueeMode` / `marquee_label` / `paint_marquee_label` | 聚焦或常驻跑马灯动画标签 | 空闲与未溢出时零唤醒休眠，聚焦停顿后往返平移 |
