# 帧事务与回滚

:::lead
双树隔离与原子回滚机制，确保节点超限或总线占线时已显示画面与焦点状态零损坏。
:::

:::specs
模块: 引擎内核 | 特性门: 默认开启 | 动态堆: 0 B | 唤醒策略: 毫秒级按需调度
:::

:::playground loop-simulator

## 工作原理

<svg class="arch-svg" viewBox="0 0 740 108" xmlns="http://www.w3.org/2000/svg">
  <rect x="6" y="10" width="128" height="44" rx="9" fill="var(--bg-soft)" stroke="var(--celadon)"/>
  <text x="70" y="36" fill="var(--text)" font-size="12" text-anchor="middle">输入 / 定时唤醒</text>
  <path d="M138 32 H164" stroke="var(--text-muted)" stroke-width="2"/>
  <rect x="166" y="10" width="134" height="44" rx="9" fill="var(--bg-soft)" stroke="var(--border)"/>
  <text x="233" y="36" fill="var(--text)" font-size="12" text-anchor="middle">更新业务状态</text>
  <path d="M304 32 H330" stroke="var(--text-muted)" stroke-width="2"/>
  <rect x="332" y="10" width="140" height="44" rx="9" fill="var(--amber-soft)" stroke="var(--accent)"/>
  <text x="402" y="30" fill="var(--accent)" font-size="12" font-weight="700" text-anchor="middle">草稿测量与比对</text>
  <text x="402" y="45" fill="var(--text-muted)" font-size="10" text-anchor="middle">超限立即回滚</text>
  <path d="M476 32 H502" stroke="var(--text-muted)" stroke-width="2"/>
  <rect x="504" y="10" width="110" height="44" rx="9" fill="var(--bg-soft)" stroke="var(--celadon)"/>
  <text x="559" y="36" fill="var(--celadon)" font-size="12" text-anchor="middle">8行条带输出</text>
  <path d="M618 32 H644" stroke="var(--text-muted)" stroke-width="2"/>
  <rect x="646" y="10" width="88" height="44" rx="9" fill="var(--bg-soft)" stroke="var(--border)"/>
  <text x="690" y="36" fill="var(--text)" font-size="12" text-anchor="middle">计算休眠</text>
  <text x="370" y="84" fill="var(--text-muted)" font-size="11.5" text-anchor="middle">仅当后台候选树与脏区全部校验通过后，才原子切换显示指针</text>
</svg>

:::cards
@item 草稿隔离与原子回滚 | 双树机制
界面重建全部写入后台草稿缓冲。一旦发生节点数或命令数超限，事务立即丢弃草稿并保留上一帧完好画面、焦点与滚动位置。
@item 传输忙锁与安全退让 | 并发防护
后台总线正在读取渲染命令时，所有高风险状态变更会先退还给调用方，待传输完成后补齐待处理重绘，避免撕裂与总线踩踏。
:::

:::steps
### 1. 仲裁时钟与忙锁
引擎首先校对单调递增时间戳并检查硬件传输状态，拒绝时间倒流或总线占线期间的非法修改。

### 2. 后台草稿建树与比对
界面声明在候选缓冲中完成布局测量，并与当前显示树逐节点 diff，仅把位置或外观改变的矩形加入脏区列表。

### 3. 原子提交与休眠仲裁
确认资源未越界后瞬时交换前后台指针，按 8 像素水平条带刷新脏区，随后综合动画与滚动惯性输出精确唤醒时间。
:::

## 典型用法

:::tabs
@tab DMA 安全事件分发
```rust
match engine.try_dispatch(input, now, dma.is_active()) {
    Ok(_) => {}
    Err(TransactionError::Busy(ret)) => { /* 保留事件，DMA 结束后重投 */ }
    Err(TransactionError::Build(err)) => { /* 查询 engine.build_failure()，旧画面安好 */ }
    Err(TransactionError::WentBackwards) => { /* 时钟未单调 */ }
}
```
@tab 休眠唤醒与热替换字库
```rust
let _ = engine.invalidate_screen(); // 熄屏唤醒或外部修改显存后标记全屏重绘
let _ = engine.reemit_commands();   // 不重建业务树，仅重放绘制命令
let _ = engine.reload_fonts(new_fonts, now);
```
@tab 页面 DSL 路由提交 (output-routing)
```rust
output_sources! {
    struct Input for DeviceModel {
        Brightness: i16 => brightness,
        Light: bool => light,
    }
}

page! {
    page CONTROLS(ROOT) {
        inputs: Input;
        theme: if light { Theme::LIGHT } else { Theme::DARK };
        Column {
            Button(THEME) { text: "Theme"; activated => Message::Theme; }
            Label(READOUT) { text: "{brightness:>3}%"; }
            Slider(BRIGHTNESS) { range: 0..=100; value: brightness; changed(v) => Message::Brightness(v); }
        }
    }
}

impl App for Device {
    type Model = DeviceModel;
    type Msg = Message;
    CONTROLS!(); // 生成 ViewState、OUTPUT_VIEW 与 on_action；动态页可用 CONTROLS!(model(Input::read))
    // update 中调用 Input::Brightness.set(model, v) 返回 Change::Sources(mask)
}
```
:::

真实完整示例见 [页面 DSL 与数据绑定](page-dsl.md) 与 [设备模板](../../../templates/device-ui/src/lib.rs)。启用 `input-trace` 的录制宿主可以调用 `Engine::try_dispatch_with_receipt`。返回值包含分发结果和是否应记录本次原始输入。成功的输入均可录制，包括没有命中控件的输入。绘制失败时，引擎根据应用已经收到的通知和保留的交互状态给出录制标记。DMA 忙、时间倒退、输入前重试失败及完整回滚的输入均返回 `false` 标记。

## 配置速查

| 接口与状态 | 含义 | 适用场合 |
|---|---|---|
| `Engine::wakeup(now)` | 返回 `Now` / `At(InstantMs)` / `OnEvent` | 主循环睡眠决策，综合动画、连发与业务截止时间 |
| `try_model_mut()` / `try_with_model()` | 仅在无活跃 DMA 时开放模型修改 | 主循环事件之外的安全属性变更 |
| `MonotonicClock32` | 严格校验单调时间与 32 位定时回绕 | 硬件计数器采样的唯一时间基准 |
| `TransactionError::Busy` / `Engine::poll_dma` | DMA 传输占用退让与双缓冲轮询 | 防止高并发帧刷新下出现并发踩踏 |
| `App::OUTPUT_VIEW` / `output_sources!` / `output_pages!` / `Change::Sources` | 字段订阅、多页共享槽位与局部属性提交 | 启用 `output-routing` 时跳过无关整页建树与绘制 |
| `Engine::build_failure()` / `commit_view()` | 查询容量溢出页与控件键并重试提交 | 事务失败保留上一帧后由应用收缩模型重试 |
