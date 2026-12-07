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
@item 强类型栈出栈回传与双页转场 | 页面路由
定长堆栈无需动态分配即可入栈编辑明细页，完成或按下返回键出栈时直接把确认或修改结果精确交还上级页面；开启双页转场后可在不增加节点预算与全屏缓冲的前提下实现真双页推拉、视差覆盖与拖动中两页内容同步实时更新。
:::

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const PAGES: &[TabPage<TabId, MyModel>] = &[
    TabPage::new(TabId::Overview, Key(10), TextRef::Static("总览"), page_overview).with_icon(IconKind::Gauge),
    TabPage::new(TabId::Settings, Key(11), TextRef::Static("参数"), page_settings).with_icon(IconKind::Sliders),
];

page! { page DASHBOARD(Key(1)) {
    theme: Theme::DARK;
    Column {
        // 方式 A：原生 TabBar + Tab + TabPanel 声明页签结构与激活页
        TabBar(Key(2)) {
            tab_layout: TabLayout::Columns(2);
            Tab(Key(10)) { text: "总览"; icon: IconKind::Gauge; checked: model.tab == TabId::Overview; activated => Msg::SelectTab(TabId::Overview); }
            Tab(Key(11)) { text: "参数"; icon: IconKind::Sliders; checked: model.tab == TabId::Settings; activated => Msg::SelectTab(TabId::Settings); }
        }
        TabPanel(Key(3)) {
            active_tab: match model.tab { TabId::Overview => Key(10), TabId::Settings => Key(11) };
            match model.tab {
                TabId::Overview => { include overview_fragment(model); }
                TabId::Settings => { include settings_fragment(model); }
            }
        }
    }
}}

// impl App 内接入页面身份与跨页焦点/滚动恢复：
page! { interactions(m) {
    page_id() => m.tab as u8;
    tab_key(k) => matches!(k, Key(10) | Key(11));
    page_restore(id) => m.saved_restore[id as usize];
    page_committed(id, focus, scroll_key, offset) => {
        m.saved_restore[id as usize] = PageRestore { focus, scroll_key, offset };
    };
}}
```
@tab 组合 Tabs 与路由栈
```rust
// 在页面 DSL 中挂载组合 TabController（只构建当前活动页，容量规划自动取全部分支最大需求）：
TabbedPages {
    keys: [Key(1), Key(2)]; model: model;
    tabs: &liuli_widgets::TabController::new(PAGES, model.active_tab)?
        .with_policy(TabsPolicy::CYCLIC_PANEL.with_activation(TabActivation::OnConfirm));
} => |ev| {
        liuli_widgets::TabController::new(PAGES, model.active_tab).ok().and_then(|t| t.selection(ev)).map(Msg::SelectTab)
    };

// 或者单独挂载页签条（Tabs，可选 layout 默认 Scroll）：
Tabs(Key(5)) {
    items: &[(Key(10), TextRef::Static("总览")), (Key(11), TextRef::Static("参数"))];
    selected: model.selected_key;
    layout: TabLayout::Wrap { max_rows: 2 };
}

// Navigator 定长零堆页面路由栈（出栈可携带强类型结果）：
let mut nav = Navigator::<Route, 8>::new(Route::Home);
let _ = nav.push(Route::EditAlarm(12));
let ret: Result<RouteReturn<Route, bool>, bool> = nav.pop_with(true);
model.local_state.retain(|page, _k| page == cur_page_id);
```
@tab Rust 构建器
```rust
let tabs = TabController::new(PAGES, model.active_tab)?
    .with_policy(TabsPolicy::CYCLIC_PANEL.with_activation(TabActivation::OnConfirm));
tabs.view(ui.raw(), [Key(1), Key(2)], model, theme)?;
// 亦提供独立页签条 Tabs::new(items, selected).layout(...).show(...) 与静态容量组件 components::tabs / components::tab_panel
```
:::

真实工程实例：[设置终端标签容器](../../../apps/settings/src/terminal.rs) · [Widget Demo 多级页签](../../../apps/widget-demo/src/pages.rs) · [Alarms Navigator 路由](../../../apps/alarms/src/lib.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 `TabBar` / `Tab` / `TabPanel` 语义**：`TabBar` 默认使用 `FocusScope::GroupImmediateWrap`（整组页签在顺序焦点导航中作为单一停靠点，组内左右键切换）并接受 `tab_layout: TabLayout::{Scroll, Wrap { max_rows }, Columns(n)}`；`Tab` 默认 `InputSpec::TRIGGER` 并接受 `text`/`icon`/`checked`（通过 `ComponentParts::with_tab` + `IndicatorLayout`/`IndicatorShape`/`IndicatorMotion` 定制指示条）；`TabPanel` 通过 `active_tab: Key` 关联活动页签并承载跨页焦点/滚动记忆。
- **`TabController` 唯一性与懒建造**：`TabController::new(PAGES, active)` 检查组内业务 ID 与控件 `Key` 唯一性，重复时原子返回 `BuildError::DuplicateKey`。`TabLayout::Columns(n)` 均分栏宽，`Wrap { max_rows }` 超出后自动退回单行横滚。
- **零堆栈与页局部状态回收**：`Navigator<R, N>` 始终保留根页；`KeyedState<T, N>` 超容量返回 `StateCapacity`，在销毁或退栈后应及时调用 `retain` 清理条目。

### 页面 DSL 语法

```rust
TabBar(K_BAR) {
    tab_layout: TabLayout::Columns(3);
    Tab(K_TAB1) { text: "总览"; checked: on; activated => Msg::Tab(0); }
}
TabPanel(K_PANEL) { active_tab: active_key; /* 当前内容页 */ }

Tabs(K_TABS) { items: ITEMS; selected: sel; }
Tabs(K_TABS) { items: ITEMS; selected: sel; layout: TabLayout::Wrap { max_rows: 2 }; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `TabController::new` / `.with_policy` / `.view` / `.selection` | 统一声明页签表头与惰性面板 | 不同页签共享 `id` 或 `key` 返回 `BuildError::DuplicateKey` |
| `TabsPolicy` / `TabActivation` / `FocusScope` | 页签激活时机（`Immediate`/`OnConfirm`）、边界夹紧与面板焦点域 | `CYCLIC_PANEL`、`DIRECTIONAL_PANEL` 等由产品策略显式选定 |
| `Tabs` / `TabPage` / `TabLayout` / `components::tabs` / `components::tab_panel` | 三模式自适应页签条构建器与静态容量辅助 | `Scroll` / `Wrap` / `Columns(n)` 布局（默认 `Scroll`）；面板容器亦可在 `Children::tab_panel` 挂载 |
| `Navigator::<R, N>` / `RouteReturn` / `KeyedState` / `StateCapacity` | 定长零堆页面栈（含 `depth`/`can_pop`/`previous`）与页局部缓存 | 与 `App::page_id` / `is_tab_key` / `page_restore` / `on_page_committed` 联动；`KeyedState` 满时返回 `StateCapacity` |
| `NavigationTransition` / `TabTransition` / `PageStage` | 双页推栈/退栈/边缘侧滑返回、方向标签转场与静止 Chrome 舞台标记（`page-transitions`） | `TabPanel` 自动作为舞台；`live_underlay` 控制拖动中是否持续刷新底页 |
