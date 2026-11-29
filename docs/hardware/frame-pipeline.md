# 图形拖动与输入延迟

测试使用 64 节点的 Widget Demo。横屏为 FK743M2-IIT6、800×480、ST HAL+LL、400 MHz，竖屏为 ESP32-S3-Touch-AMOLED-1.91、240×536。两者均使用增强档，自动输入与桌面使用同一份 `liuli-trace 1` 轨迹。

## 第一轮测量 · 路径描边

| 轨迹中的首个移动帧 | 对照实现 | 瓦片描边 |
|---|---:|---:|
| H743 路径 | 7.24 ms | 2.21 ms |
| H743 提交 | 114.46 ms | 112.42 ms |
| S3 路径 | 101.86 ms | 14.08 ms |
| S3 提交 | 182.25 ms | 93.77 ms |

H743 表中取 3 次的中位数，两份镜像还包含缓冲修复与输入调度的差异。该帧重绘 305,760 像素，当时的普通绘制约 66.55 ms。LTDC 垂直消隐等待随相位变化，各阶段的中位数不能相加推算总时间。[H743 原始记录](frame-pipeline-h743.csv)

S3 的两份固件只替换描边跨度实现。对照使用逐像素、每像素四次取样，优化实现按 32 像素分块剔除无关边，合并同一点被多条边覆盖的子样本。两份固件均保留增量条带镜像，6 个拖动帧与 2 个时钟检查点的全屏 RGB565 校验均与桌面一致。表中 S3 为各一次采集。[S3 原始记录](frame-pipeline-s3.csv)

检查器的 `stage_names` 与 `stage_us` 一一对应。栅格时间扣除嵌套子阶段。H743 的 `dma_wait_us` 是 CPU 实际等待 DMA2D 的时间，`cache_us` 是缓存维护，`write_us` 是 CPU 写入后台缓冲，`swap_us` 包括 LTDC 等待垂直消隐的时间。第一轮固件允许复制与后续 CPU 工作重叠。

## 后台缓冲的一致性

H743 在交换缓冲前收集成功写入的区域，最多保留 4 个矩形。合并的额外像素少于或等于一次启动的估算开销时合并，超过容量时合并代价最小的一对。本板将一次启动估作 256 像素。第一轮实现把最大的传输留到最后异步执行，下一次写入后台缓冲前等待并维护缓存。

按下页签的帧实际修复量由 46,254 像素降到 4,100 像素。另一次专门的回归在相距较远的两个位置各写 16×16 像素，然后在下一帧只写一个像素。在第一轮实现中，这 512 像素计入首帧。现在驱动在第二次换帧前继承这 512 像素，测试核对实际修复量和全部 384,000 个扫描像素。

## 第一轮测量 · 渲染期间的输入

`h743-input-burst.trace` 在图形页每 12 ms 注入一次移动，连续 20 次，随后释放，再按住第二个触点，推进时钟并取消。每种调度在板上重复三轮。串行对照按事件提交，每次都保留轨迹时间。中断模式由 TIM7 在渲染期间把原始事件放入与 GT911 相同的队列，线程按各自时间更新引擎，在每次截止时间合并提交。

| 60 次移动，从轨迹时间至对应提交返回 | P50 | P95 |
|---|---:|---:|
| 串行回放 | 1,028.5 ms | 1,717 ms |
| TIM7 与有界队列 | 163 ms | 208 ms |

H743 日常 ST 固件的链接符号显示，64 项队列和其同步状态共占 1,040 B 静态 RAM。中断模式下三轮全部 90 个记录的入队迟到最大 2 ms。整屏结果一致。该测试刻意使输入到达速度超过渲染速度。输入起点为脚本规定的时间，终点为 BSP 提交完成。GT911 电气采样时间、真实手指到达时间及液晶响应时间需要单独测量。

## 当前实现 · 图形区域滚动

| 图形首次露出的移动帧 | 上一轮 | 现在 |
|---|---:|---:|
| H743 普通绘制 | 66.55 ms | 5.08 ms |
| H743 提交，含 LTDC 换帧 | 112.42 ms | 37.86 ms |
| S3 普通绘制 | 33.49 ms | 12.64 ms |
| S3 提交，含显示后端 | 93.77 ms | 63.60 ms |

H743 数据取同一轨迹三次复位回放的中位数，S3 数据取同一竖屏轨迹各一次回放。H743 首个移动帧仍有约 15.54 ms 用于 LTDC 换帧等待。S3 六个移动帧的提交在 35.61–64.36 ms 之间，各帧均提交 105,336 像素。最终画面沿用本轮修改前生成的 RGB565 参考。H743 比对首次露出、连续拖动中途及结束后的整屏，S3 比对六个移动帧和两个时钟检查点的整屏哈希。[H743 原始记录](scroll-raster-h743.csv) · [S3 原始记录](scroll-raster-s3.csv)

圆角填充、描边和透明覆盖只扫描与条带相交的行。未旋转位图逐行推进源采样位置，RGB565 不透明像素直接写入条带，RLE 每行顺序解包。淡出遮罩每行计算一次透明度，在裁剪轮廓内部跳过全透明区段、批量复制全不透明区段。圆角边缘和自定义路径保留原覆盖计算。桌面测试用原始几何、单像素采样和标量透明合成分别核对这些路径。

H743 用 DMA2D 把位于 AXI SRAM 的大条带写入备用缓冲。每次换帧登记新旧缓冲的差异，下一帧成功写入后扣除覆盖区域。无活动触点且有空闲时按最多 8 行一批继承旧帧，每批之间检查输入和下一次唤醒时间；提交前完成剩余修复。碎片超出 16 个矩形时，先修复再写入，避免复制跨过本帧新内容。密集拖动的 100 次移动均无需在提交期间回填旧帧。`repair_pixels` 记录该次提交的继承量，空闲修复量不计入该列。

| 密集轨迹逐步启用的实现 | 移动样本 | 输入到提交 P50 | P95 |
|---|---:|---:|---:|
| 上一轮有界输入队列 | 60 | 163 ms | 208 ms |
| 加入按行裁剪和位图采样 | 60 | 115 ms | 139 ms |
| 加入 DMA2D 条带写入 | 60 | 88 ms | 124 ms |
| 加入按后续实际写入扣减的缓冲修复 | 60 | 69 ms | 100 ms |
| 加入不透明位图直写、遮罩区段合成和空闲修复 | 100 | 57 ms | 70 ms |

最终运行五轮，每轮 30 个输入和时钟事件，20 次移动。入队迟到最大 2 ms。此场景的实板验收门槛为入队迟到最多 4 ms、移动 P95 最多 100 ms，同时检查整屏、LTDC 欠载及传输错误。每个移动从轨迹规定的时刻独立计时，合并到同一帧的移动共享提交结束时刻。[逐事件原始记录](scroll-raster-h743.csv)

## 复测命令

在仓库根目录可执行以下 PowerShell 命令。`$demo` 使用通过 `tools/build-ui.py` 按 800×480 Showcase 容量构建的桌面可执行文件，`$probe` 和 `$serial` 分别为 SEGGER Commander 路径及探针序列号。

```powershell
$trace = 'apps/liuli-widget-demo/tests/fixtures/h743-input-burst.trace'
$out = 'target/fk743-replay'
python boards/fk743m2-iit6/build.py --profile enhanced --backend st-hal --replay-trace $trace --out $out
& $demo --showcase --size 800x480 --replay $trace --scanout "$out/reference.rgb565"
python boards/fk743m2-iit6/jlink.py --jlink $probe --serial $serial --speed 12000 --ram-writer --diagnostics --flash "$out/widget-demo.bin"
$bench = @('--jlink', $probe, '--serial', $serial, '--trace', $trace, '--reference', "$out/reference.rgb565")
python boards/fk743m2-iit6/frame-bench.py @bench --out "$out/sequential.csv"
python boards/fk743m2-iit6/frame-bench.py @bench --batch --capture-budget-ms 4 --move-p95-budget-ms 100 --runs 5 --out "$out/buffered.csv"
python boards/fk743m2-iit6/frame-bench.py @bench --repair-check --runs 1 --out "$out/repair.csv"
```

`--count` 可停在任一事件并读取物理前缓冲，`--reference` 此时应使用相同轨迹前缀生成。日常固件使用 `build.py --profile enhanced --backend st-hal --touch-irq --out target/fk743-daily`。该构建去除自动注入、SWD 回放邮箱和分段采样。

ST HAL+LL 与 Embassy 的增强固件均已通过同板空闲唤醒验收。500 ms 空闲期间没有 GT911 总线操作，触发 EXTI3 后进入 GT911 读事务。U545 的 `checks/cost-probe/menu.py` 验证三个配置均未链接触摸队列、稀疏修复器或栅格计时器，带弹簧动画的 OLED 固件为 24,348 B Flash、2,204 B 静态 RAM。
