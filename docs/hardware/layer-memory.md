# 图层存储与加速实测

2026-11-30，增强档 Widget Demo，同一份应用和渲染命令。H743 用 ST HAL+LL 后端，S3 用 Waveshare ESP32-S3-Touch-AMOLED-1.91。板端直接注入带时间戳的原始输入。U545 用独立的 OLED 整机 ELF 做关闭特性的体积对照。

## H743 · 密集输入与条带上传

每种配置跑三轮 `h743-input-burst.trace`，每轮 20 次移动，间隔 12 ms。延迟从轨迹规定的输入时间量到包含该输入的显示提交返回。每轮结束均读回 LTDC 当前扫描缓冲的 768,000 字节，与桌面 800×480 RGB565 逐字节一致。每轮都核验实际用过所选上传路径。[360 条板上记录](layer-memory-h743.csv)

| 图层存储 | 大条带上传 | 输入到提交 P50 | P95 | 图层借出峰值 | 池管理结构 |
|---|---|---:|---:|---:|---:|
| 连续 | CPU | 65.5 ms | 96 ms | 141,120 B | 64 B |
| 16 KiB 块 | CPU | 92 ms | 128 ms | 163,840 B | 16,400 B |
| 16 KiB 块 | 强制 DMA2D | 64.5 ms | 99 ms | 163,840 B | 16,400 B |
| 4 KiB 块 | 自动，实测命中 DMA2D | 67 ms | 98 ms | 147,456 B | 33,968 B |

16 KiB 固定块使用纯软件上传时超过这条轨迹的 100 ms P95 目标。相同块大小下，DMA2D 使 P95 降低 29 ms。两种块大小都预留 2 MiB 像素池。改用 4 KiB 块少借出 16,384 B，池管理结构多占 17,568 B。实验选用 16 KiB 块和自动加速（`build.py` 默认 `--layer-memory default --layer-block-bytes 16384`）。

## ESP32-S3 · 图形拖动与弹层混合

三种配置各跑一次完整的 `portrait-layer-blend.trace`。每次比较 6 个移动和 5 个时钟检查点的整屏 RGB565 FNV-1a 摘要，均与桌面 240×536 输出相同。另测了 16 KiB 块的 8 个图形拖动检查点。表中毫秒数为模型更新加显示提交；每个时刻有一次采样。数据未包含光学出画时间。[逐事件串口记录](layer-memory-s3.csv)

| 图层存储 | 混合 | 图层借出峰值 | 池管理结构 | 2310 ms 弹层帧 | 2600 ms 弹层帧 |
|---|---|---:|---:|---:|---:|
| 连续 | 软件 | 159,600 B | 64 B | 137.103 ms | 136.290 ms |
| 4 KiB 块 | 软件 | 167,936 B | 22,256 B | 137.226 ms | 136.831 ms |
| 4 KiB 块 | 强制 SIMD | 167,936 B | 22,256 B | 116.010 ms | 115.167 ms |
| 16 KiB 块 | 强制 SIMD | 196,608 B | 13,268 B | — | — |

图形拖动的混合逐像素改变前景或覆盖率，SIMD 块计数为零。弹层有大块统一覆盖色，强制 SIMD 的两个弹层帧各处理 15,544 个八像素块，软件镜像的计数均为零。在这两个采样点，同为 4 KiB 存储的更新加提交耗时分别缩短约 15.5% 和 15.8%。两种块大小都预留 1 MiB 像素池，4 KiB 块实验配置需显式传入 `--layer-memory blocks --layer-block-bytes 4096`（`build.py` 默认 `--layer-memory default --layer-block-bytes 16384`）。

在相同 4 KiB 块配置下另行构建日常固件，并以 Xtensa 工具链检查最终 ELF。软件镜像为 1,781,600 B，自动加速镜像为 1,782,752 B。后者含有 `board_blend` 和 `liuli_blend_blocks`，两者在软件镜像中均被剔除。这次编译的镜像差额为 1,152 B。

## 低端配置与分配计数

U545 带动效的 OLED 菜单完整固件为 24,348 B Flash、2,204 B 静态 RAM，关闭动效后为 19,080 B Flash、2,204 B 静态 RAM。两种配置分别通过 12 个按钮、菜单和文字像素检查点，链接审计检查了块池和图层表面符号。只启用未使用的保留效果特性的对照镜像为 19,088 B Flash。上述数字取自本轮编译和桌面参考回放，静态 RAM 口径不含运行栈。

通用 Cortex-M 参考应用通过固件、启动和栈审计，完整 ELF 占 196,236 B Flash、65,520 B 静态 RAM，从复位入口分析得到的最深调用链为 5,888 B。

桌面分配计数器覆盖连续 64 次改变尺寸、重新构建带背景滤镜的图层并呈现。固定块模式在初始化后没有调用分配、清零分配或扩容；连续模式触发了分配。事务回归同时保留旧帧和候选帧，验证容量不足后画面完整，降低需求后可以继续提交。[分配回归](../../apps/widget-demo/tests/layer_allocations.rs) · [事务与像素回归](../../apps/widget-demo/tests/composition.rs)

## 复测

以下命令从仓库根目录执行。离线 SDK 已在 `tools/bin` 提供桌面程序，其夹具位于 `liuli-widget-demo/replays`。先准备 Rust 工具链和各板的 BSP。H743 的探针路径和序列号取当前设备值，S3 的 `board.log` 为板级串口录制文件。可选的 `# meta` 应声明本板尺寸（H743 为 `800x480`，S3 为 `240x536`）与回放配置 `hybrid`，也可使用等价的配置位数值。生成器按桌面回放的格式读取元数据，在构建时报告不匹配。两块板的夹具接受非递减的毫秒时间戳、原始输入和时钟步进，`shot` 保留检查点时间。若轨迹包含宿主文本编辑、切换输入配置、改变窗口大小或直接设置焦点按压状态，生成器会报告对应时间并退出。

```powershell
$cargoDemo = "target/release/liuli-widget-demo.exe"
$trace = "boards/fk743m2-iit6/traces/h743-input-burst.trace"
python tools/build-ui.py --offline --locked --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --plan-arg showcase --plan-arg 800 --plan-arg 480 -- --bin liuli-widget-demo --release
& $cargoDemo --showcase --size 800x480 --replay $trace --scanout target/h743-reference.rgb565
python boards/fk743m2-iit6/build.py --offline --profile enhanced --backend st-hal --layer-memory blocks --layer-block-bytes 16384 --accel required --replay-trace $trace --out target/h743-replay
python boards/fk743m2-iit6/jlink.py --jlink $jlink --serial $serial --speed 4000 --ram-writer --flash target/h743-replay/widget-demo.bin
python boards/fk743m2-iit6/frame-bench.py --jlink $jlink --serial $serial --speed 4000 --trace $trace --reference target/h743-reference.rgb565 --batch --capture-budget-ms 4 --move-p95-budget-ms 100 --runs 3 --require-upload dma --out target/h743-frames.csv

$trace = "apps/widget-demo/replays/portrait-layer-blend.trace"
python boards/waveshare-s3-amoled/build.py --offline --profile widget-demo --layer-memory blocks --layer-block-bytes 4096 --accel required --replay-trace $trace --replay-check-pixels --out target/s3-replay
python boards/waveshare-s3-amoled/verify-menu.py --demo $cargoDemo --trace $trace --log board.log --check-moves --require-blend simd
python checks/cost-probe/menu.py
```

