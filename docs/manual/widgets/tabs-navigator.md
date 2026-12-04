# 标签页与页面路由栈

:::lead
懒建造多页标签栏与带强类型结果回传的定长页面栈，离开再返仍自动还原焦点与滚动偏移。
:::

:::specs
分类: 导航架构 | 节点: 仅含页签栏与当前活动页 | 状态: 24 字节 (零堆) | 单色: 粗下划线配反白页签
:::

:::playground wg-tabs-nav

## 视觉表现

:::cards
@item 懒建造与三模式页签栏 | 版面控制
标签容器支持横向滑动条、多行折行与均分列三种排版；运行时仅实例化当前可见页签的界面树，离线容量规划自动按全部子页最大值留底。
@item 跨页焦点与滚动记忆 | 状态保持
切往其他页面再返回原页签时，自动精确复原退出前的列表滚动偏移与光标高亮框；页私有局部状态随页面销毁自动安全清理。
:::

## 交互方式

:::cards
@item 轻点切页与旋钮横移 | 输入切换
点击或左右浏览选定页签后直接一步映射为强类型页标识；构建期间若检测到重复键号则立刻触发原子报错防串页。
@item 强类型栈出栈回传 | 页面路由
定长堆栈无需动态分配即可入栈编辑明细页，完成或按下返回键出栈时直接把确认或修改结果精确交还上级页面。
:::

## 接入示例

:::tabs
@tab 声明页签
```rust
const PAGES: &[TabPage<TabId, MyModel>] = &[
    TabPage::new(TabId::Overview, Key(10), TextRef::Static("总览"), page_overview).with_icon(IconKind::Gauge),
    TabPage::new(TabId::Settings, Key(11), TextRef::Static("参数"), page_settings).with_icon(IconKind::Sliders),
];

Tabs::new(PAGES, model.active_tab)?
    .with_policy(TabsPolicy::CYCLIC_PANEL.with_activation(TabActivation::OnConfirm))
    .view(ui.raw(), [Key(1), Key(2)], model, theme)?;
// 亦提供快捷函数：tab_strip(...) / tabs(...) / Children::tab_panel(...)（或 liuli_widgets::components::tab_panel）
```
@tab 事件响应
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    if let Ok(t) = Tabs::new(PAGES, m.active_tab) {
        if let Some(id) = t.selection(ev) {
            return Some(Msg::SelectTab(id));
        }
    }
    None
}
```
@tab 栈与状态回收
```rust
let mut nav = Navigator::<Route, 8>::new(Route::Home);
let _ = nav.push(Route::EditAlarm(12));
let ret: Result<RouteReturn<Route, bool>, bool> = nav.pop_with(true);

model.local_state.retain(|page, _k| page == cur_page_id);
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `Tabs::new` / `.with_policy` / `.view` / `.selection` | 统一声明页签表头与惰性面板 | 不同页签共享 `id` 或 `key` 返回 `BuildError::DuplicateKey` |
| `TabsPolicy` / `TabActivation` / `FocusScope` | 页签激活时机（`Immediate`/`OnConfirm`）、边界夹紧与面板焦点域 | `CYCLIC_PANEL`、`DIRECTIONAL_PANEL` 等由产品策略显式选定 |
| `TabPage` / `TabLayout` / `tab_strip` / `tabs` / `components::tab_panel` | 三模式自适应页签构建函数 | `Scroll` / `Wrap` / `Columns(n)` 布局及静态容量辅助（面板容器亦可在 `Children::tab_panel` 挂载） |
| `Navigator::<R, N>` / `RouteReturn` / `KeyedState` / `StateCapacity` | 定长零堆页面栈与页局部缓存 | 与 `App::page_id` / `is_tab_key` / `page_restore` / `on_page_committed` 联动；`KeyedState` 满时返回 `StateCapacity` |
