# 裸机芯片点亮与主循环

:::lead
围绕静态全零放置、八行条带渐进输出与按需低功耗休眠构建可靠固件骨架。
:::

:::specs
动态堆: 零分配 | 初始化数据段: 零拷贝 | 条带缓冲: 5120 字节 | 适配架构: Cortex-M / ESP32 / RISC-V
:::

## 接入步骤

:::steps
### 离线推导真实容量上限

使用规划工具静态测量页面节点的实际峰值，自动生成编译期精准容器容量而非手工猜测宏定义：

在 SDK 根目录运行。

```powershell
python tools/build-ui.py --app liuli-settings/Cargo.toml --plan-only --offline
```

在源码仓库根目录运行。

```powershell
python tools/build-ui.py --app apps/settings/Cargo.toml --plan-only --offline
```

### 静态零初值就位与原地构建

把引擎核心存储和条带缓冲放到未初始化静置内存区，并借助未初始化就位构造规避启动时大结构体压垮调用栈：

```rust
use liuli::prelude::*;
use liuli::render::dma::AlignedBand;

static mut UI_STORAGE: Storage = Storage::ZERO;
static mut BAND_A: AlignedBand<{ 320 * 8 }> = AlignedBand::zeroed();

let now = clock.sample(read_hw_counter());
let mut engine = Engine::<'static, 'static, MyApp, FontSet<'static>>::new_in_place_with_fonts(
    unsafe { &mut *core::ptr::addr_of_mut!(UI_STORAGE) },
    MyModel::default(),
    app_fonts(),
    Rect::new(0, 0, 320, 240),
    now,
).expect("scene fits in static capacity");
```

### 挂接显示输出与按需休眠

:::tabs
@tab 同步低功耗主循环
```rust
use liuli::core::input::TouchSample;

loop {
    let now = clock.sample(read_hw_counter());
    let cutoff = now.0 as u32;
    while let Some((t, sample)) = input_queue.pop_due(cutoff) {
        let time = InstantMs(now.0.saturating_sub(u64::from(cutoff.wrapping_sub(t))));
        if let TouchSample::Input(ev) = sample {
            let _ = engine.handle_input(ev, time);
        }
    }
    let _ = engine.tick(now);
    let _ = engine.present(&mut display, &mut BAND_A.0);

    match engine.wakeup(clock.sample(read_hw_counter())) {
        NextWakeup::Now => {}
        NextWakeup::At(t) => wait_for_interrupt_or_deadline(t),
        NextWakeup::OnEvent => wait_for_interrupt_until_event(),
    }
}
```
@tab 显示输出接口实现
```rust
use liuli::render::DisplaySink;
impl DisplaySink for MyDisplay {
    type Error = ();
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        self.set_addr_window(rect.x, rect.y, rect.w, rect.h)?;
        self.write_rgb565_pixels(pixels)
    }
}
```
:::
:::

## 验收与排障

| 现象 | 原因 | 解决方法 |
|---|---|---|
| 镜像数据段过大 | 自定义全局静态变量初值非零 | 改为零值初始化 `Storage::ZERO` 等全零构造 |
| 静置页面仍有周期刷屏信号 | 主循环固定延时而未依据唤醒状态休眠 | 当 `engine.wakeup()` 返回 `NextWakeup::OnEvent` 时彻底挂起等中断 |
| 异步传输下调用输入接口阻塞 | 后台总线正读取渲染命令 | 改用 `try_dispatch` 与 `poll_dma`（详见 [显示总线与双缓冲 DMA](../porting/display-and-dma.md)） |
