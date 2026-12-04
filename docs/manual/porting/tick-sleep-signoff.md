# 时钟、休眠与真机验收

:::lead
包含触摸抬起差分队列、无惧三十二位计数器回绕的时基转换与固件签核清单。
:::

:::specs
分类: 时钟与输入 | 溢出保护: 32位单调映射 | 验证方式: 实板串口回放与像素对比
:::

## 接入步骤

:::steps
### 触摸快照差分防丢包

硬件轮询仅上报道当前接触点集，借助接触点追踪器可在任意帧前后自动推出抬起、移动与按下严格次序，且仅当事件安全投递进队列后才推进内部状态：

```rust
use liuli::core::input::{TouchQueue, TouchSample};

let mut tracker = TouchTracker::<5>::new();
let _ = tracker.try_update(&points[..count], |raw_ev| {
    queue.push(now_u32, TouchSample::Input(raw_ev));
    Ok::<(), ()>(())
});
queue.finish_snapshot(count == 0);
```

### 时钟回绕隔离与中断解耦

将微秒或微控制器高速硬件定时器通过单调转换器折算为连续单调毫秒时间戳，确保主循环始终在严格有序的时间线推进而不发生时间倒流错误：

```rust
let cutoff_ms = clock.sample(raw_hw_cnt_u32());
let cutoff = cutoff_ms.0 as u32;

while let Some((sample_ms, sample)) = queue.pop_due(cutoff) {
    let sample_time = InstantMs(cutoff_ms.0.saturating_sub(u64::from(cutoff.wrapping_sub(sample_ms))));
    match sample {
        TouchSample::Input(ev) => { let _ = engine.handle_input(ev, sample_time); }
        TouchSample::Tick => { let _ = engine.tick(sample_time); }
        TouchSample::CancelContacts => {
            let _ = tracker.try_cancel_all(|ev| engine.handle_input(ev, sample_time).map(|_| ()));
        }
    }
}
```

### 真机签核勾选清单

点击勾选下列出厂验收条目（进度自动本地保存）：

- [ ] **零数据段初始化**：确认最终固件镜像数据段严格为零字节，静态池全部位于未初始化清零区
- [ ] **静态栈安全水位**：离线检查任务最坏调用链远低于可用栈预算上限
- [ ] **静止零总线轮询**：静止画面半秒窗口内引脚抓包确认无无效轮询波形
- [ ] **真机触摸回放一致**：采集实板串口轨迹在桌面模拟器重放得到完全一致的点击与偏移结果
- [ ] **显存逐像素核对**：读取实板显示内存并与桌面渲染基准比对零失配
:::

## 电源重连规范

> [!CAUTION]
> 低功耗模式曾关断面板外设供电时，重上电并初始化屏控芯片后须立即触发一次全屏重建，避免残存未定义显存造成局部花屏。

| 接口 | 职责 |
|---|---|
| `TouchTracker` / `TouchQueue` | 差分合成标准触摸阶段并在中断与主循环间无锁解耦 |
| `MonotonicClock32` / `InstantMs` | 把溢出回绕的 32 位硬件计数器转为单调毫秒时间戳 |
| `engine.invalidate_screen()` | 面板掉电重启或外设清屏后强制刷新整屏脏区 |
