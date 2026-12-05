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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const CAL_OUT: Output = output!(
    widget(NodeKind::Custom),
    [ref cal = Fields::Cal.source()],
    LeafUpdate::new().revision(cal.revision())
);

page! { page SCHEDULE(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        Calendar(Key(210)) {
            state: model.cal;
            width: Fill;
            height: 168;
            output: &CAL_OUT;
        }
    }
}}

page! { interactions(m) {
    pointer(Key(210), ev) => {
        let mut next = m.cal;
        next.on_pointer(ev.size, ev).then_some(Msg::Calendar(next))
    };
    action(ev) if ev.key == Key(210) => {
        let mut next = m.cal;
        next.on_action(ev).then_some(Msg::Calendar(next))
    };
    paint(Key(210), p, c) => paint_calendar(m.cal, p, c.state, c);
}}
```
@tab 本地化与部件几何
```rust
const ZH_MONTHS: [&str; 12] = [
    "一月", "二月", "三月", "四月", "五月", "六月",
    "七月", "八月", "九月", "十月", "十一月", "十二月",
];

let cal = CalendarState::new(CalendarDate::new(2026, 11, 30))
    .with_today(Some(CalendarDate::new(2026, 11, 30)))
    .with_bounds(Some(CalendarDate::new(2026, 1, 1)), None)
    .with_labels(CalendarLabels::new(&ZH_MONTHS, CalendarTitleOrder::YearFirst))
    .with_weekday_labels(["一", "二", "三", "四", "五", "六", "日"])
    .with_rtl(is_rtl);

// 绘制与触摸命中共用同一 WidgetParts 解析结果，天然支持 LTR 与 RTL：
let parts = PartMap::<46>::resolve(&CalendarParts, size, is_rtl);
let prev_rect = parts.rect(CalendarParts::PREV);
let hit = parts.hit(local_pt);
```
@tab Rust 构建器与绘制
```rust
calendar(ui.raw(), Key(210), cal, Length::Fill(1), 168, theme)?;

fn paint_model(m: &Model, k: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if k == Key(210) { return paint_calendar(m.cal, p, c.state, c); }
    Ok(())
}
```
:::

真实工程实例：[日历部件几何与 LTR/RTL 回归](../../../crates/widgets/tests/calendar_parts.rs) · [LVGL 生日日历](../../../apps/lvgl-widgets/src/pages.rs) · [单色日历面板](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- **零分配双端对齐网格 (`CalendarParts`)**：`CalendarParts` 实现 `WidgetParts`（总计 46 槽：`PREV`、`NEXT`、`HEADER`、`WEEKDAY_BAND` 及 `day_cell(0..42)`），让绘制器与 `on_pointer` 命中计算共享完全一致的区域并自动遵循 RTL 镜像（翻月箭头与日期格顺序同时镜像，测试/回归中可用 `PartMap::<46>::resolve` 直接断言）。
- **起止有效区间与多语言抬头**：`with_bounds(min, max)` 会同时阻止触摸点选与编码器逐日步进进入越界区间；`CalendarLabels` 与 `CalendarTitleOrder`（如 `YearFirst` / `MonthFirst`）支持全静态本地化月份名称与“年月/月年”抬头顺序，并可额外通过 `with_weekday_labels` 本地化七日简称。
- **窄屏字号自适应**：容器宽度收窄至微屏（如 `128 px`）时自动切换 `Small12` 字体排布 7 列，且当高度不足以容纳星期抬头时可安全降级只留日期网格。

### 页面 DSL 语法

```rust
Calendar(Key(210)) {
    state: model.cal;
    width: Fill;
    height: 168;
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `CalendarState::new` / `CalendarLabels` / `CalendarTitleOrder` | 初始化日历状态与可本地化月名/标题序 | `.with_today` 标记今日，`.with_bounds` 限制起止日界，`.with_labels` 定制月名与标题顺序 |
| `CalendarParts` | 通过 `WidgetParts` 统一计算翻月箭头、抬头、星期栏与 42 个日期格矩形 | 供绘制与指针命中共享同一套局部坐标 |
| `calendar` / `paint_calendar` | 声明日历容器与网格重绘 | 使用 `CalendarDate` 零浮点推算当月周序 |
| `date_field::{DateField, DateFieldEvent, DateFieldLabels}` | 带草稿态、年月快选器与确认/取消弹窗的日历编辑器 | 适合表单中的生日或预约日期字段，取消时不改写已提交日期 |
