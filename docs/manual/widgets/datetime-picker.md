# 日期与时间选择器

:::lead
涵盖响应式日期、十二及二十四小时时钟、倒计时长与星期循环位图，全整数格里历解算。
:::

:::specs
分类: 数值与日期 | 节点: 1 (自绘节点) | 状态: 8至20字节 (零堆) | 单色: 清晰锐利无灰阶模糊
:::

:::playground wg-datetime

## 视觉表现

:::cards
@item 高度自适应切换 | 响应式排版
充裕宽高下自动展开年月日三列滚筒；压缩到窄弹窗或百二十八乘六十四微屏后，无缝退化为单行分段内联式，杜绝裁切挤压。
@item 完整时间套件 | 外观形态
时间选择器支持两制切换与可选秒位；计时长度严守上限范围；星期重复在宽屏与微屏分别呈现圆角药丸与紧凑单字方块。
:::

## 交互方式

:::cards
@item 滚筒与字段点拨 | 触摸交互
滚筒形态下点击中间栏上下区域顺逆拨调年月日，窄行形态点中任一字段激活当前编辑位，按触摸区域精确响应增减。
@item 自动闰月夹紧与游走 | 旋钮按键
旋钮按选中时段步进增减，内置历法校验会在三月底切到二月时自动收拢到二十八日或闰年二十九日；左右与确认键依次遍历各段。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
let dp = DatePickerState::new(CalendarDate::new(2026, 11, 30))
    .with_range(CalendarDate::new(2020, 1, 1), CalendarDate::new(2035, 12, 31));
let tp = TimePickerState::new(TimeOfDay::new(7, 30, 0), true, false);
let dur = DurationPickerState::new(900, 12 * 3600);
let wk = WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS);

date_picker(ui.raw(), Key(200), dp, Length::Fill(1), 92, theme)?;
time_picker(ui.raw(), Key(201), tp, Length::Fill(1), 84, theme)?;
duration_picker(ui.raw(), Key(202), dur, Length::Fill(1), theme)?;
weekday_repeat(ui.raw(), Key(203), wk, Length::Fill(1), theme)?;
```
@tab 事件响应
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    if ev.key == Key(200) {
        let mut s = m.dp;
        if s.on_action(ev) { return Some(Msg::Date(s)); }
    }
    None
}
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let ps = canvas.state;
    match k {
        Key(200) => paint_date_picker(m.dp, props, ps, canvas),
        Key(201) => paint_time_picker(m.tp, props, ps, canvas),
        Key(202) => paint_duration_picker(m.dur, props, ps, canvas),
        Key(203) => paint_weekday_repeat(m.wk, Some(["一","二","三","四","五","六","日"]), props, ps, canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `DatePickerState` / `DateOrder` / `date_picker` / `paint_date_picker` | 响应式年月日滚筒或内联选择 | `with_range` 设定起止年界，`with_order` 支持 `Ymd`/`Mdy`/`Dmy` 本地化列序与宽度 |
| `TimePickerState` / `time_picker` / `paint_time_picker` | `12h` / `24h` 及可选秒位钟表 | 支持分列竖向拖拽、邻行点拨、旋钮 `.on_action` 与 `.on_pointer` |
| `DurationPickerState` / `duration_picker` / `duration_picker_sized` / `paint_duration_picker` | 计时长度限定选择 | 始终钳位在 `0..=max_seconds`；`duration_picker_sized` 可显式指定滚筒高度 |
| `WeekdayRepeatState` / `weekday_repeat` / `paint_weekday_repeat` | 星期循环周期位图 | 支持单点切换与横向滑动连选，含 `NONE` / `WEEKDAYS` / `WEEKENDS` / `EVERY_DAY` |
| `date_field::{DateField, DateFieldEvent, DateFieldLabels}` | 带草稿/提交弹窗与年月快选器的可编辑日期字段 | 需为字段及其弹出日历预留连续键区（含可选 `with_period_picker` 年月切换） |
| `CalendarDate` / `TimeOfDay` / `WeekdayRepeat` | 纯整数历法与时间基础类型 | `is_leap_year` / `days_in_month` / `add_months` / `format_iso` / `total_seconds` |
