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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
page! { page DATETIME(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        DatePicker(Key(200)) {
            state: model.dp; width: Fill; height: 92;
        }
        TimePicker(Key(201)) {
            state: model.tp; width: Fill; height: 84;
        }
        DurationPickerSized(Key(202)) {
            state: model.dur; width: Fill; height: 76;
        }
        WeekdayRepeat(Key(203)) {
            state: model.wk; width: Fill;
        }
    }
}}

// impl App 内集成触摸、旋钮步进与绘制：
page! { interactions(m) {
    pointer(Key(200), ev) => Some(Msg::DatePointer(ev));
    pointer(Key(203), ev) => Some(Msg::WeekdayPointer(ev));
    paint(Key(200), p, c) => paint_date_picker(m.dp, p, c.state, c);
    paint(Key(201), p, c) => paint_time_picker(m.tp, p, c.state, c);
    paint(Key(202), p, c) => paint_duration_picker(m.dur, p, c.state, c);
    paint(Key(203), p, c) => paint_weekday_repeat(m.wk, Some(["一","二","三","四","五","六","日"]), p, c.state, c);
}}
```
@tab Rust 构建器
```rust
let dp = DatePickerState::new(CalendarDate::new(2026, 11, 30))
    .with_order(DateOrder::Ymd)
    .with_range(CalendarDate::new(2020, 1, 1), CalendarDate::new(2035, 12, 31));
let tp = TimePickerState::new(TimeOfDay::new(7, 30, 0), true, false);
let dur = DurationPickerState::new(900, 12 * 3600);
let wk = WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS);

date_picker(ui.raw(), Key(200), dp, Length::Fill(1), 92, theme)?;
time_picker(ui.raw(), Key(201), tp, Length::Fill(1), 84, theme)?;
duration_picker(ui.raw(), Key(202), dur, Length::Fill(1), theme)?;
weekday_repeat(ui.raw(), Key(203), wk, Length::Fill(1), theme)?;
```
@tab 绘制与 DateField 弹窗
```rust
// DateField 把“显示/触发文本框 + 弹出日历 + 可选年月快选”打包在连续键段内：
// Model: birthday: DateField::new(BIRTHDAY, cal).with_period_picker(Key(1200))
let labels = DateFieldLabels {
    previous_year: "-1 yr", next_year: "+1 yr", cancel: "取消", confirm: "确定",
};
let mut tui = ThemedUi::new(ui, theme);
model.birthday.field(&mut tui)?;
model.birthday.overlay(&mut tui, &labels)?;
// 在 paint_model 中委托给 DateField::paint，在 on_action / on_pointer 中委托 on_action / on_pointer
```
:::

真实工程实例：[LVGL Profile DateField](../../../apps/lvgl-widgets/src/pages.rs) · [Widget Demo 日期与时间](../../../apps/widget-demo/src/showcase/inputs.rs) · [单色日期时间页](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- **高度驱动滚筒 / 内联切换**：`DatePickerState`、`TimePickerState` 与 `DurationPickerState` 基于共享滚轮引擎构建，高度充裕时自动展开多列滚筒；缩入窄弹窗或 `128×64` 微屏后自动折叠为单行横向分段微调（避免被裁剪）。`duration_picker` 采用主题默认高度，需要固定高滚筒时调用 `duration_picker_sized`。
- **历法、列序与区间约束**：`DatePickerState` 支持 `with_order(DateOrder::{Ymd, Mdy, Dmy})` 与 `with_range(min, max)`，跨月调年时自动把日数收敛到平/闰月真实天数；`TimePickerState` 支持 `12h`/`24h` 及可选秒位（12h 下可通过 `with_am_pm_labels` 本地化）；`DurationPickerState` 严格钳位在 `0..=max_seconds`。
- **星期连选与编辑草稿语义**：`WeekdayRepeatState` 同时响应单点反转和横向划动连选，支持 `with_labels` 与 `with_rtl`；`DateField` 维护草稿与提交值分离，取消关闭弹层时自动还原原日期。

### 页面 DSL 语法

```rust
DatePicker(K) { state: dp; width: Fill; height: 92; }
TimePicker(K) { state: tp; width: Fill; height: 84; }
DurationPicker(K) { state: dur; width: Fill; }
DurationPickerSized(K) { state: dur; width: Fill; height: 76; }
WeekdayRepeat(K) { state: wk; width: Fill; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `DatePickerState` / `DateOrder` / `date_picker` / `paint_date_picker` | 响应式年月日滚筒或内联选择 | `with_range` 设定起止年界，`with_order` 支持 `Ymd`/`Mdy`/`Dmy` 本地化列序与宽度 |
| `TimePickerState` / `time_picker` / `paint_time_picker` | `12h` / `24h` 及可选秒位钟表 | 支持分列竖向拖拽、邻行点拨、`with_am_pm_labels`、旋钮 `.on_action` 与 `.on_pointer` |
| `DurationPickerState` / `duration_picker` / `duration_picker_sized` / `paint_duration_picker` | 计时长度限定选择 | 始终钳位在 `0..=max_seconds`；`duration_picker_sized` 可显式指定滚筒高度 |
| `WeekdayRepeatState` / `weekday_repeat` / `paint_weekday_repeat` | 星期循环周期位图 | 支持单点切换与横向滑动连选，含 `NONE` / `WEEKDAYS` / `WEEKENDS` / `EVERY_DAY` |
| `date_field::{DateField, DateFieldEvent, DateFieldLabels}` | 带草稿/提交弹窗与年月快选器的可编辑日期字段 | 需为字段及其弹出日历预留连续键区（含可选 `with_period_picker` 年月切换） |
| `CalendarDate` / `TimeOfDay` / `WeekdayRepeat` | 纯整数历法与时间基础类型 | `is_leap_year` / `days_in_month` / `add_months` / `format_iso` / `total_seconds` |
