# 滚动与嵌套联动

:::lead
定点惯性物理、页头折叠协调、可变高虚拟列表与硬件像素搬移优化，兼顾流畅手感与低总线带宽。
:::

:::specs
模块: 滚动与列表扩展 | 特性门: 可选嵌套协调 / 像素搬移 | 动态堆: 0 B | 虚拟槽位: 与总条数无关
:::

:::playground scroll-coordinator-lab

## 工作原理

:::cards
@item 自由惯性与步进磁吸 | 两种滚动物理
支持松手后带摩擦减速的平滑滑行及越界回弹，也支持按固定步长自动对齐停靠的直接滚动模式，满足分页卡尺与长表阅读。
@item 硬件像素搬移决策 | 带宽自适应
在配备前后双帧缓冲的显存架构上，引擎会自动对比调用硬件搬移加边缘补画与整区重绘的总耗时，择优切换以降低总线负荷。
:::

:::steps
### 1. 预消费偏移折叠页头
手指下滑或上滑时，外层折叠页头可优先吞噬部分偏移量完成收缩或展开，剩余位移再驱动内部列表正文滚动。

### 2. 边界越界反馈与下拉刷新
到达列表顶部或底部继续拖拽时，未消费的余量会触发下拉刷新指示或两端微弱越界光晕。

### 3. 视口窗口按需实例化
面对成百上千条历史数据时，仅渲染视口及前后缓冲行，用上下占位块撑开总高度，保持节点总量恒定。
:::

## 典型用法

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 折叠页头与越界光晕
```rust
impl App for MyApp {
    const NESTED_SCROLL: bool = true;

    fn on_pre_scroll(m: &mut Model, _k: Key, delta: i32, _p: ScrollPhase, _now: InstantMs) -> (i32, Change) {
        m.header.on_pre_scroll(delta, m.list_y)
    }

    fn on_overscroll(m: &mut Model, _k: Key, unconsumed: i32, at_end: bool, p: ScrollPhase, now: InstantMs) -> Change {
        m.glow.on_overscroll(unconsumed, at_end, p, now)
    }
}
paint_overscroll_glow(canvas, sz, theme.accent, top_permille, bottom_permille)?;
```
@tab 不等高虚拟滚动列表
```rust
variable_virtual_list(
    ui.raw(),
    [Key(10), Key(11), Key(12)],
    model.row_count,
    &model.height_cache,
    model.scroll_y,
    viewport_h,
    ScrollPolicy::FREE,
    |list, idx, row_h| build_row(list, idx, row_h),
)?;
```
@tab 页面 DSL 与自适应虚化列表
```rust
page! { page LIST_PAGE(Key(1)) {
    theme: Theme::DARK;
    Column {
        // 搭配 VirtualListState::sync_layout 自动填充父容器视口，无需硬编码像素高
        VirtualListFill {
            keys: [Key(10), Key(11), Key(12)];
            count: model.row_count;
            row_height: core::num::NonZeroU16::new(36).unwrap();
            state: &model.list;
            policy: ScrollPolicy::FREE;
            row: slot! { |idx| from |k: Key| k.0.checked_sub(1000).filter(|i| *i < model.row_count);
                Button(Key(1000 + idx)) { height: Px(36); text: "条目 #{idx}"; activated => Msg::Open(idx); }
            };
        }
    }
}}

page! { interactions(m) {
    layout(cx) => m.list.sync_layout(cx, Key(10));
    scroll(Key(10), y) => Some(Msg::Scroll(y));
    pre_scroll(k, delta, p, now) => m.header.on_pre_scroll(delta, m.list.offset);
    overscroll(k, unconsumed, at_end, p, now) => m.glow.on_overscroll(unconsumed, at_end, p, now);
}}
```
:::

## 配置速查

| 类型 / 开关 | 用途 | 关键边界 |
|---|---|---|
| `ScrollPolicy::FREE` / `ScrollPolicy::DIRECT` | 惯性滑行与直接拖拽 / 磁吸停靠 | 在 `ui.scroll_y` 内部直属子项垂直方向**禁用** `Length::Fill(1)` |
| `NESTED_SCROLL` / `CollapsingHeader` | 折叠页头、下拉刷新与边界光晕协同 | 需配合 `on_pre_scroll` 与 `on_overscroll`（或在 `interactions` 声明同名钩子自动开启） |
| `PullToRefresh` (`for_theme`) / `OverscrollGlow` / `HeightCache` / `VirtualListState` | 主题度量自适应下拉刷新、光晕、不等高缓存与视口同步 | `PullToRefresh::for_theme` 根据主题密度与字体缩放拉动阈值；`InvalidScrollFill` 检查防止布局无限拉伸 |
| `ScrollHistory` / `ScrollCopyCost` | 控制 `scroll-copy` 硬件搬移策略 | 未配双显存的系统保持默认直接重绘即可 |
