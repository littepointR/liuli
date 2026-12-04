# 月视图日历

:::lead
包含星期抬头、六行七列日期网格、有效范围限制与今日标注的单节点零堆日历面板。
:::

:::specs
分类: 数值与日期 | 节点: 1 (自绘节点) | 状态: 24 字节 (零堆) | 单色: 空心今日框配反白选中格
:::

:::playground wg-calendar

## 视觉表现

:::cards
@item 语义日期区分 | 网格状态
顶栏内建年月抬头与左右切月按钮；网格内直观分辨禁用越界日期、今日参考标记及当前选中的实心圆角高亮格。
@item 1bpp 与窄屏适配 | 自适应缩放
单色模式下今日日期改为空心锐利外框，选中日整格反白填充；容器收窄时自动降为小字号排布七列，确保边缘完整不截断。
:::

## 交互方式

:::cards
@item 翻月按钮与点选格 | 触摸交互
点触标题栏左右箭头切换上月与下月，轻触网格中的合法日付立即更新选中状态，禁选区点击安全忽略。
@item 逐日游走与整月快翻 | 旋钮按键
转动编码器逐天步进游走并在跨月时自动翻页，自动跨过被范围限制屏蔽的区间；左右滑扫或快翻键可直切整月。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
let cal = CalendarState::new(CalendarDate::new(2026, 11, 30))
    .with_today(Some(CalendarDate::new(2026, 11, 30)))
    .with_bounds(Some(CalendarDate::new(2026, 1, 1)), None);

calendar(ui.raw(), Key(210), cal, Length::Fill(1), 168, theme)?;
```
@tab 事件响应
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    if ev.key == Key(210) {
        let mut next = m.cal;
        if next.on_action(ev) { return Some(Msg::Calendar(next)); }
    }
    None
}
fn on_pointer(m: &Model, k: Key, ev: PointerEvent) -> Option<Msg> {
    if k == Key(210) {
        let mut next = m.cal;
        if next.on_pointer(ev.size, ev) { return Some(Msg::Calendar(next)); }
    }
    None
}
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if k == Key(210) { return paint_calendar(m.cal, p, c.state, c); }
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `CalendarState::new` / `CalendarLabels` / `CalendarTitleOrder` | 初始化日历状态与可本地化月名/标题序 | `.with_today` 标记今日，`.with_bounds` 限制起止日界，`.with_labels` 定制月名与标题顺序 |
| `CalendarParts` | 通过 `WidgetParts` 统一计算翻月箭头、抬头、星期栏与 42 个日期格矩形 | 供绘制与指针命中共享同一套局部坐标 |
| `calendar` / `paint_calendar` | 声明日历容器与网格重绘 | 使用 `CalendarDate` 零浮点推算当月周序 |
| `date_field::{DateField, DateFieldEvent, DateFieldLabels}` | 带草稿态、年月快选器与确认/取消弹窗的日历编辑器 | 适合表单中的生日或预约日期字段，取消时不改写已提交日期 |
