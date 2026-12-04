# 图层的内存与加速策略

节点、绘制命令和动效槽仍由组件容量规划器确定。需要随窗口尺寸、变换或滤镜范围变化的资源，是隔离图层的 RGB565 颜色面、A4 覆盖面和背景快照。应用照常声明控件、布局和效果；创建引擎的宿主为这些表面选择存储。

| 配置 | 分配时机与约束 | 适用场景 |
|---|---|---|
| 关闭 `layers` 和 `layer-pool` | 固定容量核心，条带由调用方提供 | U545 OLED 等零堆固件 |
| `layers` | 每张表面使用连续内存，已存在的等尺寸表面可复用。默认每份命令列表有 512 KiB 图层预算 | 使用通用堆的现有应用 |
| `layer-pool` + `LayerMemory::contiguous` | 连续表面，当前帧和候选帧共用一个字节上限。成功分配还取决于堆中的连续空间 | 桌面和允许通用堆分配的设备 |
| `layer-pool` + `LayerMemory::blocks` | 初始化时保留像素块和索引。运行时每一平面可以取任意空闲块，释放后归还原池 | 希望限制峰值、消除图层外部碎片的设备 |
| `LayerMemory::supplied` | 与固定块模式相同，调用方提供两段 `'static mut` 存储，索引仍在初始化时由堆分配 | BSP 指定 SRAM、SDRAM 或 PSRAM 放置位置 |

固定块保证限定在一个引擎的图层域内。两个帧世代共享 RGB565 块，背景快照也从这里取块。A4 由独立的字节池提供。各池剩余块足够时，即使它们物理上互不相邻，也可以构造大图层。每张非空平面的最后一块最多有 `block_bytes - 1` 字节未用。较小的块减少尾部浪费，同时增加映射和跨块操作。借用中的图层持有块所有权，直到命令列表释放它们。一次 DMA 提交使用 BSP 的连续条带。

## 接入

在应用的 Cargo 特性中启用 `liuli/layer-pool`。颜色、透明度和背景捕获的格式、裁剪、像素混合与控件代码在两种存储模式下相同。

```rust
use liuli::core::layer_memory::BlockLayout;
use liuli::prelude::{BuildError, Storage};
use liuli::storage::{MemoryFootprint, MemoryPlan};

fn configure(storage: &mut Storage) -> Result<MemoryFootprint, BuildError> {
    let layout = BlockLayout::from_byte_budgets(4096, 768 * 1024, 256 * 1024)?;
    storage.configure_blocks(MemoryPlan {
        total_bytes: 2 * 1024 * 1024,
        display_bytes: 2 * 240 * 32 * 2,  // 两块传输条带
        scratch_bytes: 240 * 32 * 2 + 512, // 栅格条带与字形缓冲
        cache_bytes: 4096,
    }, layout)
}
```

在构造 `Engine` 前调用一次。布局以字节为单位，块大小为至少 2 的二次幂，两个池的容量均为整块数。`configure_blocks` 在占用像素池前检查总预算，再核对实际容量。连续模式调用 `storage.configure_memory(plan, LayerMemory::contiguous(1024 * 1024))` 即可保留相同的总图层预算。需要持续观测时，在配置前克隆 `LayerMemory` 句柄，其 `stats()` 可同时看到两个世代。

`MemoryFootprint` 汇总固定 `Storage`、双份图层描述符、池索引、像素上限及显式提供的显示、临时和缓存预算。调用方按实际同时驻留的缓冲填入三项板级费用。堆分配器头、任务栈、引擎外的应用分配及驱动对象应在 ELF 和板级报告中单列。严格块池的像素上限在初始化时已全部保留；`occupied_bytes` 是其中已借出的物理块字节，`payload_bytes` 是逻辑表面有效字节。开启 `raster-profile` 后可读出借出字节的高水位。

## 预算不足与回放

构建候选帧时同时计入上一帧。容量不足通过事务接口返回 `BuildError::LayerPixels`，保留已提交的命令和画面。读取 `Engine::build_failure()` 定位页面和控件键，`LayerMemory::stats().last_shortage` 给出最近一次预算拒绝的资源类别、请求和可用字节。模型更新可已生效，调用 `try_with_model` 缩小资源需求，再用 `commit_view` 重试。显式设置的 `Engine::set_layer_budget` 仍可对每一代施加更紧的限制。

```sh
cargo test --offline -p liuli-widget-demo --features desktop,enhanced,layer-pool --test layer_allocations --test effects --test composition --test frame_profile
cargo test --offline -p liuli-core --features layer-pool --lib layer_memory
python checks/cost-probe/menu.py
```

分配计数器包围 64 次改变尺寸的滤镜图层提交及显示。固定块模式要求分配、清零分配和扩容调用合计为零，连续存储用作阳性对照。其他测试覆盖不相邻空闲块、失败后回收、压缩 A4、背景滤镜、原始拖动的逐帧对照，以及小固件的链接裁剪。离线 SDK 中用 `python tools/check-ui.py` 运行消费者回归。

## 参考板选择

```sh
python boards/fk743m2-iit6/build.py --offline --profile enhanced --backend st-hal --touch-irq --layer-memory blocks --layer-block-bytes 16384 --accel auto --out target/fk743-st-enhanced
python boards/waveshare-s3-amoled/build.py --offline --profile widget-demo --layer-memory contiguous --accel software
```

两块板共用 `--layer-memory default|contiguous|blocks`（默认均为 `default`）、`--layer-block-bytes <n>`（默认均为 `16384`，即 16 KiB；S3 若使用 4 KiB 块需显式传入 `--layer-memory blocks --layer-block-bytes 4096`）和 `--accel software|auto|required`。H743 的块池分别为 1536 和 512 KiB，S3 为 768 和 256 KiB。H743 按大块 RGB565 条带上传选择 CPU 或 DMA2D，判定包含源区可达性与 DMA 状态，优先模式在传输故障后可整块覆写。强制模式对不满足前置条件的大上传返回错误。LTDC 扫描、后台缓冲修复和显示驱动初始化各自执行其原有协议。

S3 的可选内核处理同一前景色和 A4 透明度的行混合。可用时，8 个 RGB565 像素为一个 SIMD 块，头尾不足或不对齐的像素由标量完成。软件固件在构建时移除平台混合回调和 Xtensa 混合目标文件。强制模式在初始化时核验未对齐输入与尾部输出，核验成功后安装内核。每像素前景色或覆盖率不同的合成仍使用对应的软件算子。QSPI/DMA 发送、混合内核调用和屏幕显示延迟是三个独立指标。

实测记录给出两块板在相同存储条件下切换软件和加速后的逐帧数据、块大小的空间代价，以及 U545 完整固件的链接结果。[图层存储与加速实测](hardware/layer-memory.md)
