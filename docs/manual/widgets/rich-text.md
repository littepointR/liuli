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
支持自由组合文本颜色、粗体、下划线、删除线、图标与胶囊底框，超过最大行数自动附加省略号，全流程在栈帧内断行布局。
@item 1bpp 单色反差保证 | 二值策略
启用单色模式后，所有彩色徽章改为锐利外描边并在内部自动反相计算文字颜色，彻底避免单色屏文字糊成黑块。
:::

## 交互方式

:::cards
@item 片段级超链接命中 | 触摸交互
触控时依托排版器实时计算折叠行坐标并回传命中的链接编号，适合通知栏内嵌查看详情或立即处理等快捷操作。
@item 变长测量协同 | 自适应高度
建树之前即可离线测算真实多行包围盒宽高，适应不同语种长度膨胀；文本变化时递增修订版本号即可自动触发局部刷新。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
rich_text(ui.raw(), Key(300), Length::Fill(1), 44, theme)?;
```
@tab 事件响应
```rust
fn on_pointer(m: &Model, key: Key, ev: PointerEvent) -> Option<Msg> {
    if key == Key(300) && ev.phase == PointerPhase::Up {
        let spans = build_spans(m);
        if let Some(link) = hit_test_rich_text(None, &spans, FontId::Body16, ev.size.width, RichTextOptions::DEFAULT, ev.local) {
            return Some(Msg::OpenLink(link));
        }
    }
    None
}
```
@tab 绘制回调
```rust
let spans = [
    TextSpan::icon(IconKind::Info, theme.accent),
    TextSpan::new(" 设备运行 "),
    TextSpan::badge("正常", theme.background, theme.success),
    TextSpan::new(" · 点击 "),
    TextSpan::new("查看详情").with_underline(true).with_link(101),
];
let opts = RichTextOptions::DEFAULT
    .with_max_lines(2, true)
    .with_align(TextAlign::Center)
    .with_wrap(WrapMode::Word)
    .with_mono(theme.is_monochrome());
paint_rich_text_with(&spans, opts, props, canvas)?;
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
| `RichTextOptions` | 折行、对齐、省略号与单色模式 | `with_max_lines` / `with_align` / `with_wrap` / `with_mono` |
| `rich_text` / `paint_rich_text` / `paint_rich_text_with` | 节点声明与片段绘制 | 动态变化时调 `ui.set_custom_rev` 触发增量脏区 |
| `measure_rich_text` / `hit_test_rich_text` | 包围盒预测量与链接点击坐标命中 | `Option<&dyn TextMeasurer>` 传真实字库精确度百 |
| `Marquee` / `MarqueeMode` / `marquee_label` / `paint_marquee_label` | 聚焦或常驻跑马灯动画标签 | 空闲与未溢出时零唤醒休眠，聚焦停顿后往返平移 |
