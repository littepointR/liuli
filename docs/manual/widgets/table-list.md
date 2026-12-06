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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
use core::num::NonZeroU16;
const FIRST_ROW: u32 = 1000;

page! { page LOGS(Key(1)) {
    theme: Theme::DARK;
    Column {
        // 1. 自适应高度定高虚化列表（视口像素高由 VirtualListState 自动从布局读回）
        VirtualListFill {
            keys: [Key(500), Key(501), Key(502)];
            count: 1000;
            row_height: NonZeroU16::new(36).unwrap();
            state: &model.list;
            policy: theme.scroll_policy(ScrollPolicy::FREE);
            row: slot! { |idx| from |k: Key| k.0.checked_sub(FIRST_ROW).filter(|i| *i < 1000);
                Button(Key(FIRST_ROW + idx)) {
                    height: Px(36);
                    text: "告警记录 #{idx}";
                    activated => Msg::OpenRow(idx);
                }
            };
        }
    }
}}

// impl App 内接入滚动同步与布局自适应视口回读（无需硬编码视口高度）：
page! { interactions(m) {
    scroll(Key(500), y) => Some(Msg::ListScroll(y));
    layout(cx) => m.list.sync_layout(cx, Key(500));
}}
```
@tab 自适应高度与变高虚化
```rust
// 1. 静态传入固定视口高度的 VirtualList（搭配 VirtualRows 静态规划最大容量）
VirtualList {
    keys: [Key(500), Key(501), Key(502)];
    count: 1000; row_height: NonZeroU16::new(36).unwrap();
    offset: model.scroll_y; viewport: 180;
    row: slot! { |idx| from |k: Key| k.0.checked_sub(FIRST_ROW).filter(|i| *i < 1000);
        Button(Key(FIRST_ROW + idx)) { height: Px(36); text: "Alarm #{idx}"; activated => Msg::Open(idx); }
    };
}

// 2. 不等高条目变高自适应虚化列表（O(log N) Fenwick 树 HeightCache + 实测行高 h）
VariableVirtualListFill {
    keys: [Key(520), Key(521), Key(522)];
    count: model.row_count; cache: &model.height_cache;
    state: &model.var_list; policy: ScrollPolicy::FREE;
    row: slot! { |idx, row_h| from |k: Key| k.0.checked_sub(2000)
        .filter(|i| *i < model.row_count)
        .map(|i| (i, model.height_cache.row_height(i as usize)));
        Button(Key(2000 + idx)) { height: Px(u32::from(row_h)); text: "详情 #{idx}"; activated => Msg::OpenVar(idx); }
    };
}
```
@tab 多列表格与局部换选
```rust
const COLS: &[TableColumn] = &[
    TableColumn::new("ID", Length::Px(48), TextAlign::Start),
    TableColumn::new("名称", Length::Fill(1), TextAlign::Start),
    TableColumn::new("阈值", Length::Px(64), TextAlign::End),
];

// Rust 构建器挂载多列表格（或使用 DataTable { ... }）
data_table(ui.raw(), 800, COLS, rows_slice, model.selected_row, 28, theme)?;

// 在 on_action 中用 data_table_row_action 解码点击行：
if let Some(row) = data_table_row_action(ev, 800, COLS.len(), rows_slice.len()) {
    return Some(Msg::SelectTableRow(row));
}
```
:::

真实工程实例：[Alarms 千条虚化列表](../../../apps/alarms/src/lib.rs) · [页面 DSL 虚化列表测试](../../../checks/capacity-consumer/tests/page_dsl.rs) · [手册多列与变高虚拟列表](../../../apps/manual-demo/src/lib.rs)

## 接口速查

### 特殊属性与语义约束

- **三连键与主轴撑满禁令**：所有虚化列表 `keys` 依次代表 `[ScrollY 滚动容器, 顶部透明占位, 底部透明占位]`；滚动容器的直属子项沿滚轴方向禁止设置 `height: Fill`（否则布局校验直接报错 `LayoutError::InvalidScrollFill`）。
- **行主键稳定性与零全量分发**：每行根节点必须使用由业务记录派生的稳定键（如 `Key(FIRST_ROW + idx)`）而非屏幕视口槽位号；在页面 DSL 的 `slot! { |idx| from lookup_fn; ... }` 中事件派发只调用 `lookup_fn(event.key)`，不会循环重建不可见行。需要完全适应父容器尺寸时优先选用 `virtual_list_fill` / `variable_virtual_list_fill` 配合 `VirtualListState::sync_layout`。
- **表格局部换选与容量键距**：`data_table` 为表头与每行单元格按 `base_key + stride * row` 分配键（`base_key` 间隔须留足整表单元格总数）；启用 `output-routing` 时可用 `SelectableTable`（`selectable_table!` + `Output::when_key_changes`）使表格换选仅重算旧行与新行。

### 页面 DSL 语法

```rust
VirtualList {
    keys: [K_LIST, K_TOP, K_BOT]; count: n; row_height: rh; offset: off; viewport: vp;
    row: slot! { |idx| from row_lookup; ... };
}
VirtualListFill {
    keys: [K_LIST, K_TOP, K_BOT]; count: n; row_height: rh; state: &m.list; policy: ScrollPolicy::FREE;
    row: slot! { |idx| from row_lookup; ... };
}
VariableVirtualListFill {
    keys: [K_LIST, K_TOP, K_BOT]; count: n; cache: &m.cache; state: &m.list; policy: ScrollPolicy::FREE;
    row: slot! { |idx, row_h| from row_lookup; ... };
}
DataTable {
    base_key: 800; cols: COLS; rows: rows_slice; selected_row: m.sel; row_height: 28;
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `VirtualList` / `virtual_list_fill` / `VirtualListState` | 固定行高千条列表虚化（可选 `.policy(...)` / `policy:`）与滚动/焦点状态器 | `virtual_list_fill` 配合 `VirtualListState::sync_layout` 自适应父容器高度；静态容量由 `VirtualRows::<RECORDS, HEIGHT, VIEWPORT>` 推导 |
| `variable_virtual_list` / `variable_virtual_list_fill` / `HeightCache` | 支持不等高条目的 `O(log N)` Fenwick 树虚化 | `variable_virtual_list_fill` 配合 `VirtualListState::sync_layout` 自适应父容器高度，配合 `App::on_scroll` 与 `App::on_scroll_update` (`ScrollPhysics`) |
| `data_table` / `TableColumn` / `data_table_row_action` | 多列表头、斑马行表格与行激活解码 | 为表头和各行保留连续 `base_key + stride * row` 区间，`data_table_row_action` 解码行索引 |
| `SelectableTable` / `selectable_table!` (`output-routing`) | 将整张表的行与单元格绑定到同一选中字段 | 换选时通过 `Output::when_key_changes` 仅重算旧行与新行输出 |
