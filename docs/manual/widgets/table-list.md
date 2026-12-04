# 表格与千条虚化列表

:::lead
包含结构化多列斑马条纹表格，以及不足十五个节点槽位流畅滚动千条记录的视口虚化列表。
:::

:::specs
分类: 数据与列表 | 节点: 固定视口窗口槽位 | 状态: 32位滚动偏移 (零堆) | 单色: 整行反白标定选中条目
:::

:::playground wg-table-list

## 视觉表现

:::cards
@item 固定槽位窗口切片 | 内存零膨胀
列表仅在可视窗口前后各挂载一条预渲染缓冲条目，其余数据通过上下透明占位高度模拟完整滚动条，轻松承载上千条报警日志。
@item 斑马多列表与变高虚化 | 排版扩展
数据表格自带语义对齐列宽，推荐配合横向滚动容器适配二百四十像素窄屏；记录不等高时可选变高虚化器与行高缓存协同排布。
:::

## 交互方式

:::cards
@item 定点惯性拖动与跟滚 | 触摸与焦点
拖拽释放遵循全整数定点惯性衰减规律；使用编码器将焦点移至可视框边缘条目时，引擎自动补滚视口保证下一条目可见。
@item 业务主键防焦点错位 | 稳定性规范
列表行必须以业务主键构造唯一节点标识，严禁复用视口屏幕下标，避免顶部插入或删除记录后错移焦点框或误触发画。
:::

## 接入示例

:::tabs
@tab 虚化列表
```rust
use core::num::NonZeroU16;

// keys = [scroll_container, top_spacer, bottom_spacer]
virtual_list(
    ui.raw(),
    [Key(500), Key(501), Key(502)],
    1000,
    NonZeroU16::new(36).unwrap(),
    model.scroll_y,
    180,
    |list, idx| {
        let mut ui = ThemedUi::new(list, theme);
        ui.button(Key(1000 + idx), TextRef::Static("Alarm"), IconKind::None, ButtonVariant::Ghost)
    },
)?;
```
@tab 滚动同步
```rust
fn on_scroll(_m: &Model, k: Key, offset: i32) -> Option<Msg> {
    if k == Key(500) { return Some(Msg::SetListScroll(offset)); }
    None
}
```
@tab 多列表格
```rust
let cols = [
    TableColumn::new("ID", Length::Px(48), TextAlign::Start),
    TableColumn::new("名称", Length::Fill(1), TextAlign::Start),
    TableColumn::new("阈值", Length::Px(64), TextAlign::End),
];
data_table(ui.raw(), 800, &cols, rows_slice, model.selected_row, 28, theme)?;
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `virtual_list` / `virtual_list_with_policy` / `virtual_list_fill` / `VirtualListState` | 固定行高千条列表虚化与滚动/焦点状态器 | `virtual_list_fill` 配合 `VirtualListState::sync_layout` 自适应父容器高度；静态容量由 `VirtualRows::<RECORDS, HEIGHT, VIEWPORT>` 推导 |
| `variable_virtual_list` / `variable_virtual_list_fill` / `HeightCache` | 支持不等高条目的 `O(log N)` Fenwick 树虚化 | `variable_virtual_list_fill` 配合 `VirtualListState::sync_layout` 自适应父容器高度，配合 `App::on_scroll` 与 `App::on_scroll_update` (`ScrollPhysics`) |
| `data_table` / `TableColumn` / `data_table_row_action` | 多列表头、斑马行表格与行激活解码 | 为表头和各行保留连续 `base_key + stride * row` 区间，`data_table_row_action` 解码行索引 |
| `SelectableTable` / `selectable_table!` (`output-routing`) | 将整张表的行与单元格绑定到同一选中字段 | 换选时通过 `Output::when_key_changes` 仅重算旧行与新行输出 |
