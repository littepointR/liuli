# 单个动画叶的命令数变化

Mono 控件页的徽标按钮在松开时结束反色反馈。一次真实指针回放中，144 ms 的第 37 号命令是按钮末尾的 `Overlay`，176 ms 时消失，后面还有 23 条命令。原实现重新发射整页命令，调用一次无关光标的 painter。现在引擎验证这次变化、保留旧画面的其他命令；采样成功后统一发布固定位置的修改和末尾的增删，搬移连续后缀及其条带掩码，修正随后叶的绑定位置。176 ms 时光标 painter 的调用数降为零。[完整命令与主机画面对照](../results/command-tail-host.csv)

可接受的变化限于一个已有命令的叶末尾增减一个独立的 `Overlay` 或 `RoundedOverlay`，旧、新范围均须留在裁剪内，且命令预算容得下结果。合成组、多处同时改形、资源命令增删以及普通属性更新中的不定长变化走完整发射。独立的 Mono 回放检验实际像素。额外压力测试把变化叶放在有裁剪的兄弟之前，依次插入、删除再插回，逐条核对命令和 Y 条带掩码；同一事务内两处增长或命令缓冲已满时核对原始命令表。[压力测试](../../../crates/core/src/paint/palette.rs) · [事务与发布顺序](../../../crates/core/src/paint/behavior.rs)

## U545 CPU 回放

160 MHz U545 运行 Mono 真实应用与同一份生产容量声明，诊断回放打开指针输入，使用 320 × 480 逻辑视口。7 条指针输入加 9 个时钟事件均取自原始主机记录。两份诊断固件只切换规划开关。起点在 `try_advance` 之前，终点在输入分发、模型更新和命令提交完成之后；绘制和采图不在计时区间内。每个变体先完整渲染 16 个检查帧并核对全部 RGB565 像素的 FNV64，再采样 30 轮。实板执行的是 CPU 回放，物理 OLED 不参与此次测量。

| 时点和负载 | 关闭 P50 | 开启 P50 | 开启 P95 | 开启最坏 |
| --- | ---: | ---: | ---: | ---: |
| 144 ms，反馈命令数稳定 | 74,249 | 74,426 | 74,426 | 74,427 |
| 176 ms，删除按钮覆盖层 | 407,208 | 75,358 | 75,358 | 75,358 |
| 208 ms，反馈命令数稳定 | 72,687 | 72,860 | 72,862 | 72,862 |
| 240 ms，反馈命令数稳定 | 72,825 | 73,003 | 73,004 | 73,004 |

单位为 CPU 周期。176 ms 的提交从 2,545.05 降至 470.99 µs；144 ms 和 208 ms 的稳定采样各增加约 1.1 µs。16 个时点的 P50 相加从 21.509 降至 19.425 ms。单独测得搬移 23 条命令及掩码的中位数为 1,976 周期，满 277 槽缓冲向右搬移 276 条为 21,711 周期。[逐轮 DWT 周期、命令数与帧校验](../results/command-tail-cycles.csv) · [搬移成本](../results/command-tail-moves.csv) · 运行 ELF、原始读回与探针记录（本地归档 `../results/command-tail-board.tar.gz`，未入库）

## 编译取舍

控件库在 Mono 按钮 painter 上声明这个能力。主机规划器只有遇到带该 painter 和状态动效的节点才给产品计入需求。旧计划缺少该项时保持原来的回退行为。最终是否编译还取决于动效和路由是否启用。按相同方式构建 U545 Mono 生产映像，Flash 从 463,720 增至 464,744 B，静态 RAM 均为 55,760 B。诊断回放的全程实际栈峰从 15,820 增至 15,844 B。关闭动画以后，两份 447,568 B 映像的 SHA-256 完全相同。LVGL Widgets 当前生产计划为 0。这里的采用理由是 Mono 的实际触发帧收益和设备预算；其他主题按各自的实际 painter 和回放决定是否声明。[生产映像与哈希](../results/command-tail-images.csv) · 四份生产 ELF（本地归档 `../results/command-tail-products.tar.gz`，未入库） · [Mono 计划](../results/command-tail-mono-plan.txt) · [LVGL 计划](../results/command-tail-lvgl-plan.txt) · [栈水位与原固件恢复](../results/command-tail-board.json)

从仓库根目录执行以下命令。采集脚本验证目标探针和已有整片备份，最后恢复原固件并读回全部 512 KiB。

```sh
cargo test --offline --release -p liuli-core --features output-routing,part-painters animated_overlay_splice
python3 checks/demo-migration/command-tail/build.py
python3 checks/demo-migration/command-tail/collect.py --backup target/incremental-architecture/probe-u545/flash-before.bin
```
