# A/B/C 板测方法

实验基线为 `90934982d0b18996f2211d77fe419f4f418edeb8`。`prepare.py` 从 Git 导出该提交到 `target/local-update/source`，只在副本内插入实验入口和计数器。主仓库的应用、引擎、BSP 和 SDK 可以继续独立开发。

## 工作负载

[trace.csv](trace.csv) 的每行是一个虚拟 16 ms 帧。T 设置十倍摄氏温度，B 通过 TerminalApp 的亮度更新处理器取整至 5%，P 切页，U 改单位，W 收窄标签并允许换行。每批按列出的次序执行所有输入，再检查一次是否要提交。往返批会执行两次业务修改。空行只调用空闲呈现。这里的输入起点是应用收到采样值，没有纳入物理触摸识别和传感器读取。时钟驱动逻辑按虚拟帧运行，板上计算和显示总线按实际速度运行。

三种固件使用同一个 TerminalModel、同一套字体、一个命令缓冲、相同容量和每条带 8 行的呈现路径。每个目标有三种场景。

| scale | U545，128×64 | H743，800×480 |
|---|---|---|
| 0 | 10 节点紧凑页 | 10 节点紧凑页 |
| 1 | 40 节点紧凑页 | 100 节点紧凑页 |
| 2 | 原 Dashboard / Settings 页面内容 | 原 Dashboard / Settings 页面内容 |

紧凑页通过增加静态节点改变树规模，亮度滑块、百分比和温度读数共用业务字段。节点数包括容器。原页面直接调用项目的页面构建器，实验副本把亮度行和温度卡提取成可独立调用的函数。单位与换行是注入的依赖对照。两页通过显式输入切换，未装载终端的顶栏和导航栏。主比较采用仓库的发布优化，U545 为 `opt-level=s`，H743 为 `opt-level=3`，均使用 LTO 和一个 codegen unit。U545 的同轨迹 `opt-level=3` 对照保存在 补充数据（本地归档 `results/u545-opt3.tar.gz`，未入库）。各帧温度值、百分比与滑块的可见矩形保存在 [geometry.csv](results/geometry.csv)。

## 三种提交路径

- **A 整页**。状态修改触发常规 `Engine::commit_view`，从根构建、协调，通过整页命令预检并生成命令。呈现沿用引擎脏区。
- **B 子树**。在已有候选池内重新声明温度卡或亮度行，遍历该小树，将本实验中依赖模型的属性同步到保留节点。命令预检与生成仍从根开始。
- **C 属性**。稳定拓扑下直接格式化目标属性。可复用的文本命令通过节点槽读取新文本。滑块调用原绘制器，把新命令暂存在同一缓冲尾部，校验长度后仅复制对应范围。尺寸、换行、字符串容量或命令数不兼容时，使用当前模型整页提交。单位、布局策略和切页的显式变化也走整页。一次回退只提交当前状态。

B、C 是针对这些固定拓扑和依赖实现的实验路径。普通应用仍使用仓库原有 API。引入通用能力时仍需覆盖可变拓扑、焦点、动画、资源耗尽和提交重试。实验未测静态模板或绑定生成。

## 计时、图像与资源

DWT 在每帧第一次业务修改前开始计时。`build_cycles` 截至提交返回，`total_cycles` 截至呈现结束。采图、主机读数和计算分位数都在该区间外。U545 按 160 MHz、H743 按 400 MHz 换算。每个输入、规模、方案分别统计 P50、最近秩 P95 和最坏值。主计时使用 `timing` 构建；每个场景第 0 次额外采图，统计剔除该次和单独的 `counts` 审计构建。

- U545 使用项目的 SSD1306 页存和 ST I²C 中断驱动。每个成功 AUTOEND STOP 在 IRQ 内计数，数据阶段记录实际发送的负载字节。每页自提交至最后一个成功 STOP 中断的周期和、自提交至前台确认完成的时间分别记录为 `stop_irq_cycles`、`transport_wait_cycles`。前台等待包含中断处理，实验没有单独剖分 IRQ 的纯 CPU 占用。OLED 的核对覆盖每帧全部 1024 字节，读回位置是成功发送后提交的页存。
- H743 使用项目的 Display、DMA2D、双缓冲和 LTDC 换帧。固件按帧检查活动前缓冲地址和 FIFO/传输错误，捕获完整前缓冲并无损游程编码。DMA 等待、换帧等待、修复像素和 DMA 上传次数独列。
- 主机参考用 A 强制整屏重绘。每个板测检查点解码后都与参考逐字节比较。`summarize.py` 另行核验不同方案、重复次数的输入数、提交次数、发送像素、OLED 负载和 STOP 数。
- `counts` 额外记录实际声明节点、协调时复制的保留节点、绘制访问（含预检）、写出的命令、小子树检查数和命令复制数，以及命令缓冲和单个文本池的占用高水位。每帧的总节点数、文本槽、文本字节和命令数亦在 CSV 中。计数器原子操作的耗时只存在于审计构建。
- `production` 是运行同一负载的发布优化实验固件，关闭采样结果、回读邮箱、图像快照和计数器，启动时刷栈供 SWD 读取高水位。Flash 使用可烧录二进制的加载跨度，静态 RAM 使用链接地址的实际占用，含对齐。两者均包含实验应用、字体和板级驱动。H743 两块外部扫描缓冲共 1,536,000 B，另列于内存表。

## 复现

在仓库根目录运行以下命令。工具需提供 Rust Cortex-M 目标、Clang、GNU Arm binutils 和已锁定的离线 Cargo 依赖。U545 使用 OpenOCD，H743 使用 SEGGER J-Link Commander 和仓库的 pylink 持久连接工具。可通过 `LIULI_PROBE_PYTHON` 指向已安装 pylink-square 的 Python 解释器。

```sh
python3 checks/local-update/prepare.py
for mode in a b c; do
    python3 checks/local-update/build.py host "$mode" timing || exit 1
done
target/local-update/host-a-timing target/local-update/oracle oracle
for mode in a b c; do
    target/local-update/host-"$mode"-timing target/local-update/oracle || exit 1
    for board in u545 h743; do
        for sample in timing counts production; do
            python3 checks/local-update/build.py "$board" "$mode" "$sample" || exit 1
        done
    done
done
```

采集程序的 `--backup` 参数指向对应板完整的原始 Flash 转储。程序检查探针序列号、芯片和当前 Flash 与备份的一致性，才开始装载固件。结束时写回本轮涉及的扇区，并校验完整 Flash。本次采集的调用如下。

```sh
python3 checks/local-update/collect.py u545 --backup target/local-update/u-original.bin --runs 30
python3 checks/local-update/collect.py h743 --backup target/local-update/h-original.bin --runs 30
python3 checks/local-update/summarize.py
```

H743 的报告区为 NOLOAD，跨复位保留。采集器先停核复位并清空邮箱，对每个请求等候同序号完成，再以 1024 字节为上限分块双读。首次采集使用固定等待，在请求 1 时读到旧应答 4；整轮已剔除。该次原始读回（本地归档 `results/h743-rejected-capture.tar.gz`，未入库） 保留用于复核。

每个板目录的 `*-timing.csv`、`*-counts.csv` 是逐帧原始记录。`*.frames.gz` 解压后按同一 CSV 的 `image_offset` 与 `image_length` 取帧。板级原始文件的 `run=0` 行对应图像，`run>0` 为无采图重复。生产内存与实际固件 SHA-256 可由 [production-memory.csv](results/production-memory.csv) 查找。
