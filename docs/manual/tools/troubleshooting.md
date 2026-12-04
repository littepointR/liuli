# 占用基线与报错速查

:::lead
实测闪存与静态内存资源基线，配合支持关键字即时过滤的错误排查指南。
:::

:::specs
基准目标: Cortex-M4F 与 ESP32-S3 | 数据段: 零字节 | 静止轮询耗时: 43 纳秒
:::

## 实测资源占用对比

<div class="info-card">
  <div class="bar-stat"><div class="bar-top"><span>极简 2 节点裁剪 (Flash / .bss)</span><b>98,744 B / 3,024 B · .data = 0 B</b></div><div class="bar-track"><div class="bar-fill celadon" style="width:49%"></div></div></div>
  <div class="bar-stat"><div class="bar-top"><span>默认 64 节点全功能 (Flash / .bss)</span><b>152,260 B / 67,976 B · .data = 0 B</b></div><div class="bar-track"><div class="bar-fill amber" style="width:75%"></div></div></div>
  <div class="bar-stat"><div class="bar-top"><span>图层与混合缓冲 (Flash / .bss)</span><b>179,508 B / 72,348 B · .data = 0 B</b></div><div class="bar-track"><div class="bar-fill amber" style="width:92%"></div></div></div>
  <div class="bar-stat"><div class="bar-top"><span>复杂排版与多点手势 (Flash / .bss)</span><b>183,564 B / 72,348 B · .data = 0 B</b></div><div class="bar-track"><div class="bar-fill amber" style="width:95%"></div></div></div>
</div>

- 主流微控制器实板测量下，整帧连续操作中位耗时九毫秒，弹窗整帧七十四毫秒（其中总线发送十六毫秒），单指令向量混合加速近八倍。
- 详细实测报告：[真机验收记录](../../qualification.md) · [可定制性链接探针审计](../../customization-cost-audit.md)

## 错误排查速查

<input type="search" class="inline-filter" data-filter-input placeholder="输入错误名即时定位根因（例如：UnstableViewport、WentBackwards、NoDamage、DmaFaulted、Nodes）..." />

| 错误枚举与变体 | 触发原因 | 修复对策 |
|---|---|---|
| `BuildError::Nodes` / `ItemLimit` | 建树节点超出 `LIULI_MAX_NODES` 或列表限制 | 改用 `virtual_list`；互斥页用 `ui.variant`；重跑 `--plan-only` |
| `BuildError::Depth` / `CustomChildren` | 嵌套超过 `LIULI_MAX_DEPTH` 或自定义子项过多 | 减少无效包裹容器并扁平化层级 |
| `BuildError::TextBytes` / `TextSlots` | 动态文字缓冲超出 `LIULI_MAX_TEXT_BYTES` | 固定文案改传 `TextRef::Static("...")` |
| `BuildError::Commands` | 绘制队列命令超过 `LIULI_MAX_COMMANDS` | 减少高频碎点描画或放大 `LIULI_MAX_COMMANDS` |
| `BuildError::DuplicateKey` | 同帧中不同元素共用同一 `Key` | 动态列表循环务必按 `Key(base + idx as u32)` 偏移 |
| `BuildError::NestedModal` | 同时开启多于一个 `OverlayPolicy::Modal` | 关闭前置弹窗或改为 `OverlayPolicy::LightDismiss` |
| `BuildError::InvalidRange` | `min > max`、`step <= 0` 或表键区间溢出 | 校对闭区间参数与按键基址步距 |
| `BuildError::Sparklines` / `Effects` / `PartStyles` / `LayerPixels` / `MotionCurves` / `LayoutExtras` / `PathEdges` | 对应辅助特性池容量预算不足 | 运行 `--plan-aux` 估算并调大 `[env]` 配置 |
| `BuildError::UnsupportedEffect` | 使用了高级特效但未打开 `layers` / `surfaces` | 核对 `Cargo.toml` 特性列表 |
| `BuildError::UnmatchedEnd` / `UnclosedContainer` / `NoRoot` / `MultipleRoots` / `GenerationExhausted` / `InvalidKind` / `InvalidScrollFill` | 树界标未闭合、无效节点种类或代际耗尽 | 统一使用 `ui.column/row` 闭包接口并规范容器填写 |
| `BuildError::ViewportRequired` / `FontsRequired` / `TextBudgetRequired` | 容量规划器探测到视口、字体行高或动态文本预算未声明 | 改用 `capacity_full_for` / `capacity_full_with_fonts` 或 `with_text_budget` |
| `BuildError::Layout(LayoutError)` / `LayoutError::InvalidScrollFill` | 滚轴方向子元素设置了自适应撑满 `Length::Fill(1)` | 滚动主轴子项尺寸改用固定 `Px` 或自适应 `Content` |
| `LayoutError::UnstableViewport` | 父节点随子项弹性扩张又作为固定测量锚点 | 父容器改为明确 `Fill(1)` 或固定像素值 |
| `LayoutError::EmptyTree` | 候选树中没有任何可布局节点 | 检查根组件声明路径 |
| `TransactionError::WentBackwards` / `TimeError` | 新传入时间戳倒流小于 `last_now` | 接入 `MonotonicClock32` 处理 32 位定时回绕 |
| `TransactionError::Busy(ev)` / `DispatchError` | 后台 DMA 占线读取命令区或分发/事务异常 | 待空闲后重新投递返回给调用方的事件 `ev` |
| `PresentError::NoDamage` | 画面无像素改变而跳过刷屏 | 属正常省流提示，直接按成功处理 |
| `PresentError::DmaBusy` / `DmaFaulted` / `Target(E)` | 异步通道忙碌、总线故障或底层 `DisplaySink` 报错 `E` | 故障时等待外设停止并执行 `recover_from_fault` + `invalidate_screen()` |
| `PresentError::BufferTooSmall` / `ShortGlyph` | 条带缓冲小于 `width * band_h` 或外存字库截断 | 放大 `BandTarget` 尺寸并核对外置闪存 `ReadAt` 实现 |
| `PresentError::ViewPending` | 首帧或候选树尚未完成构建 | 确认先执行初始化及当轮 `tick` |
