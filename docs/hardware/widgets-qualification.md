# Widgets 三页验收与实板复验

## 软件证据

执行下列命令会在 `target/lvgl-semantic/index.html` 生成可按尺寸和操作切换的双画面对照，在同目录的 `result.json` 保存输入轨迹摘要、截图摘要、像素数及各自的采样时刻。首次联网构建会按 SHA-256 验证 LVGL 源码归档，已有归档可以指定 `--archive 文件 --offline`。对照程序也支持从解压的 SDK 根目录运行。下方 Cargo 命令使用仓库工作区；在 SDK 中把 `-p liuli-lvgl-widgets` 换成 `--manifest-path apps/lvgl-widgets/Cargo.toml`，把 `-p liuli-widgets` 换成 `--manifest-path liuli-widgets/Cargo.toml`。

```sh
python3 checks/lvgl-reference/compare.py
cargo test --release --locked -p liuli-lvgl-widgets --all-features
cargo test --release --locked -p liuli-widgets --all-features --test appointment_date --test cartesian_chart --test slider_readout
```

每个尺寸的 22 个检查点覆盖原始点击与输入、取消手势、选日、按压读数、横拖、旋针、通知开关、调色和切页返回。对每个实现，分别比较相同字体、时钟与数据的主机和 Cortex-M4 帧。两种实现之间比较意图和可见结果，保留各自的坐标、字体、光栅格式和时序。琉璃采用显式日期确认，支持按键及旋钮，使用自己的字体、主题、图表数据与动画时钟。[意图清单](../../checks/lvgl-reference/intents.tsv) · [消费者](../../apps/lvgl-widgets/examples/semantic-reference.rs)

主机测量的同一 800×480 帧中，访客数据更新发送 187,716 像素，指针可见时的页面更新发送 104,996 像素。下表记录渲染带高度对整帧命令重放次数的影响。计数包括同时可见的其他控件。[测量用例](../../apps/lvgl-widgets/tests/readout_gestures.rs)

| 带高 | RGB565 暂存字节 | 访客更新重放命令 | 指针可见时重放命令 |
| ---: | ---: | ---: | ---: |
| 1 | 1,600 | 4,365 | 2,615 |
| 3 | 4,800 | 1,523 | 903 |
| 8 | 12,800 | 622 | 368 |
| 17 | 27,200 | 348 | 197 |

## H743 和 ESP32-S3

同一个 `semantic-reference` 消费者按尺寸生成 `input.trace`、逐帧的小端 RGB565、PNG 和 `states.tsv`。构建使用生产应用的容量计划。带高可设为 1 至 32 行。以下命令在仓库根目录运行，S3 的完整镜像还需要导出 ESP-IDF 和 Xtensa Rust 环境。CI 上传两种板的链接镜像、ELF、静态段统计和对应的输入／帧数据。

```sh
cargo run --release --locked -p liuli-lvgl-widgets --example semantic-reference -- 800 480 target/widgets-h743
cargo run --release --locked -p liuli-lvgl-widgets --example semantic-reference -- 240 536 target/widgets-s3
python3 boards/fk743m2-iit6/build.py --lvgl-widgets --backend embassy --profile enhanced --band-height 32 --replay-trace target/widgets-h743/input.trace --out target/widgets-h743-fw
python3 boards/waveshare-s3-amoled/build.py --lvgl-widgets --profile enhanced --band-height 32 --replay-trace target/widgets-s3/input.trace --replay-check-pixels --out target/widgets-s3-fw
```

H743 将增量画面提交给 LTDC。烧录回放固件后，用 `frame-bench.py` 的 `--count` 在每个 shot 处停止，`--reference` 指向同名 RGB565。命令输出前缓冲像素比对及按事件记录的模型更新至提交时间、DMA 等待、写入、交换和修复像素。开启 `--stack-watermark` 可读取诊断固件的 128 KiB DTCM 栈填充区。每次从复位开始重复采样；已有密集拖动轨迹继续使用原先的门槛。新场景的实测时间待采集。[H743 采集器](../../boards/fk743m2-iit6/frame-bench.py) · [原密集轨迹与门槛](frame-pipeline.md)

S3 的增强回放按成功提交给面板的矩形维护 PSRAM 镜像；基础回放在命名检查点全量提交后散列。应用的字体随代码链接。UART 输出检查点、内存低水位和主机参考的同格式散列。保存一次完整启动的日志后运行下列命令，缺帧、错误页面或像素摘要不一致都会报错。QSPI 提交流和屏幕实际出光属于不同测量。[S3 校验器](../../boards/waveshare-s3-amoled/verify-widgets.py)

```sh
python3 boards/waveshare-s3-amoled/verify-widgets.py --reference target/widgets-s3 --log board-uart.log
```

每份 `sections.json` 列出 ELF 中各装载段、地址、长度、静态 RAM 段合计、条带暂存及 ELF／镜像 SHA-256。H743 单条 RGB565 暂存由 8 行改为 32 行，静态空间增加 38,400 字节。S3 除暂存还保留两个交替 DMA 缓冲，三个缓冲共从 11,520 增至 46,080 字节；增强回放另在 PSRAM 保存 257,280 字节扫描镜像。板级栈和动态分配峰值需配合现场高水位计数。CI 产物 `liuli-fk743m2-firmware`、`esp32s3-widgets-basic`、`esp32s3-widgets-enhanced` 和 `liuli-u545-oled` 保存对应版本的实际段表。[静态资源报告生成器](../../checks/lvgl-reference/firmware_report.py)

## U545 与离线 SDK

U545 保留 128×64 SSD1306 单色 Demo。单键原始按压序列进入时钟页、切换月历，将焦点移至 11 月 30 日、进入编辑、跨到 12 月 1 日，退出后继续导航。每个停稳点保存控制器实际采用的 1,024 字节页数据，与主机 OLED 月历数字笔画回归相互补充。接板后用 `verify_showcase.py --require-i2c` 核对面板提交后的 8,192 个像素、传输字节、P50/P95 和栈高水位。[B1 参考生成](../../boards/nucleo-u545re-q/examples/showcase_reference.rs) · [OLED 数字笔画](../../apps/mono-demo/tests/mono_showcase.rs) · [板级说明](../nucleo-u545re-q.md)

```sh
cargo run --release --locked --manifest-path boards/nucleo-u545re-q/Cargo.toml --features showcase --example showcase_reference -- target/oled-checkpoints
python3 checks/package-sdk.py --previous-sdk /path/to/previous-sdk.zip
```

兼容验证从指定的历史 ZIP 中复用原始 `device-ui` 源码、示例、资源和 Cargo.toml，再用新包内的依赖生成锁文件，经过正式容量规划入口编译并运行 headless preview。这两个开发快照均使用版本号 1.0.0，锁文件中的包校验和随源码变化。当前三页消费者也在隔离的 Cargo 缓存和离线源中单独运行测试。U545 的常规及诊断 ELF、H743 三页基础 BIN 随带有对应工具链的 SDK 打包。
