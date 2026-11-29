# 按需裁剪与容量预算

:::lead
构建前由宿主自动测算并发节点与辅助池峰值，不使用的控件、特效、阴影与词库在链接后零占用。
:::

:::specs
模块: 容量规划与静态裁剪 | 工具: 构建规划脚本 | 最小探针: 97,192 B Flash · 3,024 B RAM
:::

:::playground budget-calculator

## 工作原理

:::cards
@item 并发树代数精准算峰值 | 不靠猜尺寸
多标签与互斥切换页面之间仅取最复杂单页的最大消耗而非简单相加，千条虚拟滚动表亦按单屏可见视口推导固定上限，既安全零堆又绝不超配浪费。
@item 功能双闸门彻底断死代码 | 用即付费
未在代码中调用的高级控件自然被编译器清除；阴影、矢量图标、滑块动效、触摸或后台传输状态机等内核机制还可通过环境变量置零彻底摘除。
:::

:::steps
### 1. 用语义原语区分互斥与叠加
在界面声明中使用互斥切换包装替换手写分支条件，用可选包装标注叠加弹框，以便工具精准统计并存上限。

### 2. 编译前执行零开销规划测算
调用桌面规划工具离线评估应用树在所有目标分辨率下的需求峰值，生成精准的数组界限常量。

### 3. 按需置零关闭多余功能开关
针对极小闪存产品在工程配置中按需关闭阴影、图标或动画，让链接后可执行文件进一步压低体积并完全省去相应内存区。
:::

## 典型用法

:::tabs
@tab 声明结构分流以压缩峰值
```rust
// 互斥页面使用 ui.variant，系统仅取并发最大值而非累加：
ui.variant(model.page, &[PageId::Dash, PageId::Settings, PageId::Diag]);

// 并存弹层使用 ui.optional，纳入叠加并发上限：
if ui.optional(model.confirm_open) {
    centered_confirm_dialog(ui, keys, labels, theme)?;
}
```
@tab 离线自动规划编译常量
```powershell
# 推导最大节点数、层级深度与文本槽位峰值
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features enhanced --plan-only --offline

# 同步核算阴影、部件覆写与弹层等辅助表容量
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features enhanced --plan-aux --offline
```
:::

## 配置速查

:::details 查看全部 [env] 级静态边界与 0/1 裁剪变量
| 分类 | 配置变量名 |
|---|---|
| 树与绘表上限 | `LIULI_MAX_NODES`、`LIULI_MAX_DEPTH`、`LIULI_MAX_TEXT_SLOTS`、`LIULI_MAX_TEXT_BYTES`、`LIULI_MAX_COMMANDS`、`LIULI_MAX_DAMAGE` |
| 按需辅助池 (可置 0) | `LIULI_MAX_EFFECTS`、`LIULI_MAX_ANIMATIONS`、`LIULI_MAX_PART_STYLES`、`LIULI_MAX_LAYOUT_EXTRAS`、`LIULI_MAX_SPARKLINES` |
| 核心开关 (0/1 裁剪) | `LIULI_MASKS`、`LIULI_SHADOWS`、`LIULI_ICONS`、`LIULI_TAB_INDICATOR`、`LIULI_SCROLL`、`LIULI_POINTER`、`LIULI_REPEAT`、`LIULI_METRICS`、`LIULI_DMA` |
| 手感与缓存调优 | `LIULI_DRAG_THRESHOLD_PX`、`LIULI_REPEAT_DELAY_MS`、`LIULI_REPEAT_PERIOD_MS`、`LIULI_FONT_SLOTS`、`LIULI_KERN_CACHE_SLOTS`、`LIULI_IME_CANDIDATES` |
:::
