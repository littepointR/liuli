# 显示总线与双缓冲 DMA

:::lead
同步刷新接口、流式字节适配器与编译期所有权互斥的双缓冲乒乓队列协同在同一套渲染管线。
:::

:::specs
分类: 显示适配 | 对齐: 32字节缓存行 | 安全模型: 三态显存所有权流转
:::

:::playground dma-band-visualizer

## 接入步骤

:::steps
### 接入同步输出或标准适配器

首次硬件调试只需实现矩形区域像素写入；遇到缺少硬件方向寄存器的竖横混排面板或第三方绘图库时，可零成本外包旋转或像素转换适配器：

:::tabs
@tab 同步接口直连
```rust
use liuli::render::DisplaySink;
impl DisplaySink for MyLcd {
    type Error = ();
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        self.set_window(rect.x, rect.y, rect.w, rect.h)?;
        self.push_pixels(pixels)
    }
}
```
@tab 字节流与软件旋转
```rust
let mut chunk = [0u8; 320 * 8 * 2];
let mut sink = ByteWindowSink::new(my_byte_bus, screen_rect, ByteOrder::BigEndian, &mut chunk)?;
let mut rot = RotatedDisplaySink::<_, { 320 * 8 }>::new(&mut sink, Size::new(240, 320), Rotation::Deg90);
let mut eg = EgDisplaySink(my_eg_display);
```
:::

### 开启双缓冲并发传输

将两条八行条带缓冲交由协调器调度。外设发送当前缓冲时，处理器可以计算下一条带。带有数据缓存的板卡应按缓存行对齐缓冲区（可选 `AlignedBand4`、`AlignedBand8`、`AlignedBand16`、`AlignedBand`（32 B）或 `AlignedBand64`），并在发送前清理对应的缓存行。下例使用 32 字节对齐的 `AlignedBand`。

```rust
use liuli::render::dma::{AlignedBand, DmaCoordinator};

// 启动时由板级代码提供两块缓冲区的独占借用。
fn display_dma<'a>(
    band_a: &'a mut AlignedBand<{ 320 * 8 }>,
    band_b: &'a mut AlignedBand<{ 320 * 8 }>,
) -> DmaCoordinator<'a> {
    DmaCoordinator::new(&mut band_a.0, &mut band_b.0)
        .with_wire_order(ByteOrder::BigEndian)
}

let mut dma = display_dma(band_a, band_b);
let status = engine.poll_dma(&mut dma, &mut dma_sink)?;
```

### 撕裂同步与总线异常重装

当接入面板帧同步信号脉冲时，将边沿中断接入防撕裂门控以锁定传输起跑窗口；若发生硬件超时等传输故障，待通道停止后重新交回两条缓冲并标记整屏重建即可：

```rust
te_gate.on_te_edge();
if matches!(err, PresentError::DmaFaulted) {
    dma.recover_from_fault::<()>(buf_a, buf_b)?;
    engine.invalidate_screen()?;
}
```
:::

## 接口速查

| 类型或接口 | 职责 | 说明 |
|---|---|---|
| `DmaCoordinator` / `DmaSink` | `FreeBand` → `ReadyBand` → `InFlightBand` 并发管理 | 保证处理器与总线不会同时写入同一条带 |
| `AlignedBand` / `DmaCacheOps` / `NoCacheOps` | `32 B` 缓存行对齐与 `clean_dcache_range` | 无数据缓存微控制器可直接传入 `NoCacheOps` |
| `TeGate` / `TeMode` | 硬件行场同步窗口控制 | 含 `Immediate` 与 `WaitForTe` 防撕裂门控 |
| `DisplaySink` / `ByteWindowSink` / `EgDisplaySink` / `RotatedDisplaySink` | 同步刷屏、字节端序转换与软件旋转适配 | 无需分配全屏缓冲 |
