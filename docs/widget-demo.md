# Widget Demo 功能展台

运行 SDK 中的 `tools/bin/liuli-widget-demo`（Windows 使用 `.exe`）默认打开原生桌面模拟窗口（传入 `--web` 可启动浏览器预览并打印本机地址）。六个页面共用库里的 Tabs。横屏和竖屏使用同一份页面声明，标题和语言、主题操作按文字测量。空间紧张时，页签栏移到下一行，页签最多换成两行，仍放不下即可横滚。顶部页签用跟随标签宽度的下划线标明活动页，切页时下划线平移。控件样例页使用带圆角的填充选中态和淡变。两处都通过主题配置库里的 Tabs。

| 页面 | 可以动手验证的功能 |
|---|---|
| Overview（仪表） | 调整负载与采样模式，观察温度仪表、趋势折线与柱形图、渐变卡片和实时计数。竖屏向上滑动可看到后续示例。 |
| Themes（色盘） | 切换 Liuli / MD1 / MD2 / MD3 / iOS / Fluent 六套设计系统、明暗极性、色板与模态/Toast 弹层效果。 |
| Controls（控件） | 操作六种按钮变体、徽标确认与提示条，拖动弧形旋钮、有刻度滑块和数值编辑器，点选复选框、单选项、分段选择器以及 27 种内置图标。 |
| Views（布局） | 在第二组顶部子页签中切换 `List & Cards`（滑动列表与横滚卡片）、`Menu`（共享多级选单）、`Coordinated`（千条动态列表与吸顶协同滚动）和 `Table & Flex`（数据表与弹性排布）。 |
| Inputs（输入） | 在三个子页签中验证 `Keyboard`（屏幕软键盘与拼音/T9、阿拉伯文/天城文）、`Pickers`（滚轮、下拉框与多行文本编辑器）和 `Structured`（定点小数、PIN/IPv4/Hex 与日期时间选择）。 |
| Graphics（图形） | 旋转 RGB565 图片、切换 2.5D 玻璃/实心翻转卡片与贝塞尔心形遮罩，对比 Standard / Snappy / Reduced 动效预设，切换 16 种页面转场并点 Replay 重播。 |

竖屏回归轨迹 `portrait-catalog.trace` 从首页开始，点击顶部菜单、在竖屏视图中向上滑扫、操作控件与切页，逐帧核对增量渲染与全屏参考输出。

从源码运行横屏、竖屏和固定轨迹回放：

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --size 240x536
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --replay apps/widget-demo/replays/landscape-style.trace --scanout target/theme.rgb565
~~~

动效页的竖屏轨迹为 `portrait-motion.trace`。控件页的横竖屏轨迹分别为 `landscape-widgets.trace` 和 `portrait-widgets.trace`，覆盖顶部切页、预设确认、列表滚动、图形操作、按钮与软键盘输入。从解压的 SDK 运行时，把命令中的程序换成 `tools/bin/liuli-widget-demo`，轨迹路径从 `liuli-widget-demo/replays/` 开始。H743 可通过 J-Link 注入同一条横屏轨迹，并与桌面输出比对。

~~~sh
python boards/fk743m2-iit6/jlink.py --speed 12000 --themed-motion apps/widget-demo/replays/landscape-style.trace target/theme.rgb565
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --replay apps/widget-demo/replays/landscape-widgets.trace --scanout target/widgets.rgb565
python boards/fk743m2-iit6/jlink.py --speed 12000 --widget-samples apps/widget-demo/replays/landscape-widgets.trace target/widgets.rgb565
~~~

布局页的 `landscape-strip-fling.trace` 在横滚区中段松手。下面的实板回放自动注入触摸，从 LTDC 帧缓冲采样松手后的卡片边缘，并将停止后的内容区与桌面逐像素比较。

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --replay apps/widget-demo/replays/landscape-strip-fling.trace --scanout target/fling.rgb565
python boards/fk743m2-iit6/jlink.py --speed 12000 --strip-fling apps/widget-demo/replays/landscape-strip-fling.trace target/fling.rgb565
~~~

图形页的 `landscape-composition.trace` 从首页进入展台，滑动图形页，使渐隐卡片完整进入视口。桌面回放逐帧核对增量输出和整屏参考渲染。H743 使用同一轨迹，比对停止后的页签和内容区域。

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --size 800x480 --replay apps/widget-demo/replays/landscape-composition.trace --scanout target/h743-composition.rgb565
python boards/fk743m2-iit6/jlink.py --speed 12000 --widget-samples apps/widget-demo/replays/landscape-composition.trace target/h743-composition.rgb565
~~~

滚动时，增强渲染器按图层的局部坐标比较前后帧。检查器的 `retained_layer_pixels` 包含部分可见图层复用的像素。完整平移可直接合成，露出新区域时只补画缺少的部分。图层内渐变的 RGB565 抖动相位随图形移动。需要读取背景的效果独立校验背景，内容无法确认相同时重新绘制。单纯的蒙版在缓存预算不足时使用有界条带内的分块合成。

横屏轨迹在 995 ms 同时更新滚动视口与底部采样信息。检查器中的 `invalidated` 和 `planned_windows` 分别给出失效区域和选定的提交窗口，`estimated_pixel_cost` 以等效像素表示。此帧在桌面提交 278,730 像素。1100 ms 卡片完整可见，平移 15 像素可复用全部 28,224 个源像素。

S3 可在诊断固件中自动运行竖屏轨迹。在已导出的 ESP-IDF 环境中构建并按板卡指南烧录，保存 115200 波特率串口输出，再用对应的桌面增强版比较停止帧。

~~~sh
python boards/waveshare-s3-amoled/build.py --profile widget-demo --replay-trace apps/widget-demo/replays/portrait-composition.trace --out target/s3-scroll
python boards/waveshare-s3-amoled/verify-menu.py --demo target/release/liuli-widget-demo.exe --trace apps/widget-demo/replays/portrait-composition.trace --log target/s3-scroll.log
~~~

（Linux 与 macOS 去掉桌面可执行文件名的 `.exe` 后缀，下同。）

2026-11-29，Waveshare ESP32-S3-Touch-AMOLED-1.91 在同一设备上对照旧版 `e7895d7` 与本次实现。每版重启运行三轮，每轮六次移动，每次提交 80,520 像素。下表每列取 18 帧的中位数。更新与提交总耗时的 P95 分别为 464.1 和 234.5 ms。

| S3 实测，毫秒 | 旧版 | 本次 |
|---|---:|---:|
| 输入更新至提交结束 | 461.1 | 154.1 |
| 提交全过程 | 445.0 | 136.9 |
| 提交期间在显示接口外的耗时 | 439.0 | 130.6 |
| 显示接口内的转换、提交与等待 | 6.0 | 6.2 |

串口的 `dma_observed_us` 包含排队至取回 DMA 结果的区间，与 CPU 绘制可重叠。停止帧 128,640 个 RGB565 像素的 FNV-1a 为 `2449c93c`，与桌面回放相符。竖屏轨迹主要测到图层复用的收益，横屏回归单独覆盖多窗口提交。

### 滚动搬移与合成耗时

带双缓冲的后端可启用 `liuli/scroll-copy`，在 `DisplaySink` 上提供 `ScrollHistory::new(ScrollCopyCost { .. })` 和 `copy_from_committed`。使用默认历史或省略历史时，渲染器直接重绘。拖动、惯性、焦点跟随和程序设置偏移均经过同一提交入口。

每次提交先规划直接重绘的窗口和条带。对每个滚动视口与脏区相交的可搬矩形，渲染器比较前后两帧的绘制命令，算出露出、遮挡和内容变化所需的补画，再用相同规则规划补画窗口。后端用同一单位给出普通像素、半透明矩形混合、复制像素、每行维护和复制启动的相对成本。`PresentCost` 的条带开销用于两条路径，双缓冲的潜在修复成本包含搬移目的地。H743 实际只修复后续写入未覆盖的像素。每帧最多采用一个总成本严格低于直接重绘的候选。权重属于显示后端，应用和控件只设置滚动偏移。

历史记录只在成功提交后更新。分配历史失败或后端拒绝复制时，沿用普通条带绘制。显示内存因休眠或外部写入失效时，后端应清除历史，并调用 `Engine::invalidate_screen`。复制、条带或换帧出错后，提交器会自动请求整屏重绘。

H743 增强固件使用 DMA2D 从已提交的前缓冲读取，写入后台缓冲，等待搬移完成后绘制暴露区域和有变化的内容。部分被搬移的像素会被后续绘制覆盖。在桌面生成参考画面时，使用与板端相同版本的 800×480 Showcase 容量配置，以便连同显示容量的页脚一起对照。`--framebuffer-copy` 模拟低成本内存复制。通过 `AppSession::enable_framebuffer_copy_with_cost` 可传入目标板的窗口与搬移成本，回放同一输入。

~~~sh
python tools/build-ui.py --offline --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --plan-arg showcase --plan-arg 800 --plan-arg 480 --action run -- --bin liuli-widget-demo --release -- --showcase --size 800x480 --framebuffer-copy --replay apps/widget-demo/replays/landscape-composition.trace
~~~

2026-11-29 在 FK743M2-IIT6 上先采集按重绘面积选择搬移的基线。用同一个 ST HAL+LL 增强诊断镜像（CRC32 `8fef855a`）开关滚动搬移，交替各跑五遍，每遍从复位开始。下表为每个输入位置的中位数，时间由板上周期计数器测得。提交包括搬移、绘制、条带写入和 LTDC 换帧。表中时间戳取自输入夹具，实际处理时刻另见原始数据。

| 拖动时间戳 | 重绘像素（关 → 开） | 搬移像素 | 搬移调用 | 提交耗时（关 → 开） |
|---|---:|---:|---:|---:|
| 950 ms | 266,760 → 115,175 | 234,000 | 15.63 ms | 109.69 → 109.70 ms |
| 995 ms | 278,730 → 104,246 | 214,500 | 29.20 ms | 87.43 → 87.43 ms |
| 1100 ms | 266,760 → 51,746 | 255,060 | 34.36 ms | 52.07 → 52.07 ms |

在最初的搬移对照实验中，995 ms 帧少重绘了 62.6% 的像素，条带写入由 28.41 ms 降至 5.70 ms。搬移调用包括等待上帧的后台缓冲修复、缓存维护和 DMA2D 复制，共花费 29.20 ms。扣除 LTDC 换帧调用后的提交耗时由 73.47 ms 增至 79.21 ms，换帧调用由 13.95 ms 降至 8.22 ms。三个拖动位置均未测得提交提速。由于上一帧仍在处理，两种模式实际开始处理 995 ms 输入的中位时刻均为 1060 ms。[逐帧原始数据](hardware/fk743-scroll-copy.csv)

在 950、995、1100 ms 的拖动位置和 1600 ms 的停稳位置分别读回正在扫描的 LTDC 前缓冲。开关搬移各四幅，每幅 384,000 个 RGB565 像素全部与同位置桌面参考一致。所有采样帧均未观察到 LTDC FIFO 欠载或传输错误标志。

#### 按后端成本选择后的实板结果

同一块 H743、同一份 59 节点展台和同一条轨迹，改用成本规划后再次复测。为固定对照，诊断镜像（CRC32 `f32513db`）使用基线的展台页面和当前渲染库。分别禁用搬移和启用自动选择，每种配置从复位开始跑五遍。三个拖动位置共 15 次自动决策都选择直接重绘，开关两组的四个整屏检查点均与桌面一致。995 ms 帧两组提交中位数均为 87.46 ms。950 ms 帧自动模式为 109.74 ms，直接重绘为 108.73 ms，这一差值包含候选规划和不同轮次的换帧等待。[原始输入回放计时](hardware/fk743-scroll-policy-replay.csv)

另外用一个 640×320 视口连续滚动，每帧移动 4 像素。两种场景共用底色和彩条，第二种额外绘制四个覆盖视口的随内容移动的半透明矩形。每组复位三次，每次五个移动帧，表中为 15 帧中位数，包含 LTDC 换帧等待。两种配置在每个场景的停稳前缓冲逐像素一致。

| 场景 | 自动选择 | 重绘像素（直接 → 自动） | 提交耗时（直接 → 自动） |
|---|---|---:|---:|
| 不透明色块 | 重绘 | 204,800 → 204,800 | 35.57 → 35.57 ms |
| 四层半透明矩形 | 搬移 202,240 像素，补画 4 行 | 204,800 → 2,560 | 53.36 → 35.57 ms |

H743 的初始成本按普通重绘每像素 60、复制每像素 65、每行维护 4,000 个相对单位估算，顶层半透明矩形每个混合像素额外计 10。这些权重用于估算相对成本。普通像素和搬移的比例参考同板对照，混合权重取保守估值。其他显存配置应重新标定。模型对复杂绘制采用保守估计，独立合成组和缓存中的子命令不会重复计入混合收益。实板采样记录到 LTDC 提交完成。[色块与半透明场景计时](hardware/fk743-scroll-policy-layers.csv)

S3 保留流式传输。对恒定或按行淡出的遮罩，恒等变换下的普通合成可逐行计算遮罩强度，圆角边缘仍按原覆盖率计算。2026-11-29 在同一块 S3 上使用相同分段计时配置分别回放一次，每次六个移动帧，每帧均发送 80,520 像素。

| 六个移动帧的中位数 | 优化前 | 优化后 |
|---|---:|---:|
| 输入更新至显示接口提交完成 | 174.5 ms | 89.4 ms |
| 提交全过程 | 156.7 ms | 71.4 ms |
| 显示接口内部 | 6.35 ms | 6.36 ms |

1100、1150、1200 ms 三帧的图层合成从 107.3–107.5 ms 降至 22.0–22.1 ms。950 ms 帧首次露出更多图形，优化后路径、渐变及阴影仍花费 106.5 ms。该历史数据把路径、渐变和阴影合并计时。当前检查器的六项分段依次为普通绘制、文字、路径、合成、渐变、阴影，JSON 的 `stage_names` 给出对应名称。时间扣除嵌套的子阶段，像素数按命令与当前条带的包围盒交集计数，包含重复覆盖。S3 串口另列 `dma_wait_us`，记录取回 DMA 事务时实际等待的时间。

像素验证固件可单独启用 `--replay-check-pixels`。它在调试内存中保存成功提交的增量条带，每次移动和显式时钟检查点均计算整屏校验和。该模式的耗时包括保存条带的成本，对比时应在两份固件上使用相同选项。竖屏轨迹的六个移动帧和停止帧均与桌面 RGB565 输出相符。

~~~sh
python boards/waveshare-s3-amoled/build.py --profile widget-demo --replay-trace apps/widget-demo/replays/portrait-composition.trace --replay-check-pixels --out target/s3-pixels
python boards/waveshare-s3-amoled/verify-menu.py --check-moves --demo target/release/liuli-widget-demo.exe --trace apps/widget-demo/replays/portrait-composition.trace --log target/s3-pixels.log
~~~

U545 的日常 OLED 配置关闭滚动搬移与分段计时。此次在 NUCLEO-U545RE-Q 上通过 SWD 自动驱动 PC13，12 个停稳画面各有 8,192 个像素与参考值一致。完整 Flash 加载跨度为 24,348 B，静态 RAM 为 2,204 B，实测栈高水位为 2,896 B，两项合计 5,100 B。

2026-11-28，FK743M2-IIT6 使用 ST HAL+LL 增强固件完成上述卡片轨迹，LTDC 帧缓冲前 430 行的 344,000 个 RGB565 像素与桌面一致。底部 50 行包含随板上时钟变化的统计信息。固件 CRC32 为 `e0383927`，桌面整帧参考文件的 SHA-256 为 `e2eb9f73c8f560ac17d5a021e8010c4aff06fb093d4a7df375c71ce2d4b6c377`。

调节页的 `landscape-focus-shapes.trace` 用触摸打开控件页，再用前进和后退导航在旋钮、滑块间切换。结束时焦点回到旋钮，手柄位置和页签选择保留。模拟器逐帧验证重绘，H743 通过 SWD 向相同的输入入口注入导航，读取 LTDC 帧缓冲比对页签及内容区。

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run --locked --offline -- --bin liuli-widget-demo --release -- --size 800x480 --replay apps/widget-demo/replays/landscape-focus-shapes.trace --scanout target/h743-focus-shapes.rgb565
python boards/fk743m2-iit6/jlink.py --speed 12000 --widget-samples apps/widget-demo/replays/landscape-focus-shapes.trace target/h743-focus-shapes.rgb565
~~~

2026-11-28，FK743M2-IIT6 的 ST HAL+LL 增强固件 `f41f7e8a`（CRC32）完成这条轨迹。LTDC 前 430 行共 344,000 个 RGB565 像素与桌面一致，底部 50 行为实时统计区。桌面整帧参考的 SHA-256 为 `9856c140c66fd01c5660b8594901016fac09bacc9575d0fa4aa62a50757b942c`。

首屏回归 `startup-focus.trace` 依次覆盖冷启动、向前导航、向后导航、按下空白区和松手。2026-11-28 在 FK743M2-IIT6 的 ST HAL+LL 增强档 Widget Demo（固件 CRC32 `a8053f03`）上验证。五个检查点分别对照整条 800×48 顶栏，均与桌面一致。结束后板子复位回到触摸首页。

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action build --locked --offline -- --bin liuli-widget-demo --release
python boards/fk743m2-iit6/jlink.py --speed 12000 --startup-focus target/release/liuli-widget-demo.exe
~~~

## Spool 便携录音台

使用 `--studio` 打开这个独立产品风格的例子。

Spool 用一盘磁带串起整套控件。打开 **Tapes** 选一条素材，录音台会载入它的名字、时长和波形。点 **Play** 开始走带，再去 **Mixer → Routing** 换输入源、调增益。回到 **Deck** 可以看到新设置，播放位置也会继续前进。

<img src="hardware/widget-deck-wide.png" width="640" alt="Spool 横屏录音台，左侧为磁带和时间轴，右侧为播放和波形控制">

在解压的 SDK 里运行 `tools/bin/liuli-widget-demo --studio`（Windows 使用同名 `.exe`），默认打开原生桌面模拟窗口（传入 `--web` 启动浏览器预览并打印本机地址）。默认使用 240 × 536 的单列界面，`--size 800x480` 切换横屏双栏。**Day / Night** 切换配色，**Back** 回到上一级。预览器支持原始指针、导航键和 Shift + 点选检查器。

## 录一条新素材

1. 在 **Deck → New take** 调整输入增益，点 **Start recording**。计时和输入电平随引擎时钟推进。启用 Cue markers 后可以在录制中打点。
2. 点 **Finish take** 停表，再选 **Save take** 或 **Discard**。在确认框内按返回可继续录制。保存后回到 Deck，新录音已经装载。
3. 打开 **Tapes**，新录音在库顶。点选任意素材后回到磁带库，滚动位置与选中行会恢复。

这是 UI 演示。音频信号由模型生成。1,000 条预置素材按需构建，每次运行还能保留最近八条新录音的元数据。重启会开始新的会话。

<img src="hardware/widget-home.png" width="200" alt="竖屏磁带播放页"> <img src="hardware/widget-library.png" width="200" alt="录音库按行显示素材和时长"> <img src="hardware/widget-text.png" width="200" alt="可编辑的现场笔记和录制清单">

| 操作位置 | 在应用里能做什么 |
|---|---|
| Deck → Fade | 同时预览播放位置与三次缓出的淡入包络，可暂停、续播或倒带。选择 0.6、1.2 或 2.4 秒，下一次在 Deck 开始播放时会使用这个淡入时长。 |
| Deck → Sleeve | 给磁带套盖章，切换悬浮高度和饰面。增强档可翻面、改变整层透明度、调整毛玻璃与底纹。 |
| Mixer → Routing / Line check | 选择 Mic、Line 或 Aux，编辑输入增益，发测试音查看信号历史和电平。 |
| Mixer → Deck artwork | 调整磁带图案的旋转、透明度和缩放，主屏同步使用这组设置。 |
| Tapes → Cue stamps | 从 11 种图章中选择打点标记。Mixer 可开关打点，横屏主台会显示最近一次标记和时间。 |
| Tapes → Notebook | 增强档支持多文字系统的笔记编辑、组合输入、快捷标签和房间底噪记录清单。 |

<img src="hardware/widget-animations.gif" width="200" alt="播放头和淡入包络同步推进"> <img src="hardware/widget-data.png" width="200" alt="输入信号检查"> <img src="hardware/widget-tilt.png" width="200" alt="翻转中的磁带套">

~~~sh
tools/bin/liuli-widget-demo --studio --headless
tools/bin/liuli-widget-demo --studio --screenshots widget-shots
tools/bin/liuli-widget-demo --studio --replay recorded.trace
~~~

无头模式用原始触摸录制、保存、重新载入和播放，验证停表、列表偏移与焦点恢复；也覆盖界面切换、逐帧像素对照、选中框、翻转、文本组合和可取消动效。使用 `--port 0` 可为交互模式分配空闲本机端口。

日常开发可运行 `python tools/check-ui.py`，同时执行控件目录和告警产品的无头回归。[离线运行和编写夹具](sdk.md#无人值守的-ui-回归)

从仓库源码启动录音台：

~~~sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo -- --studio
~~~

参考板固件包内的 `widget-demo.bin` 与日常告警程序共用分区表。功能展台使用随应用链接的两档 LF4 字库。已安装本框架的板子可单独替换应用分区。空白板的完整写入步骤见板级指南。使用 SDK 从源码重建演示固件：

~~~sh
python boards/waveshare-s3-amoled/build.py --profile widget-demo --offline --out target/widget-demo
~~~

## 早期表面效果的实板基准

下表记录 2026-11-24 的演示固件。在 Waveshare ESP32-S3-Touch-AMOLED-1.91 上，测试固件通过原始指针输入打开演示并翻转卡片。每种模式推进 16 个动画时刻，间隔为 40 ms 的虚拟时间。下表按实测墙钟耗时排序，取第 8、16 帧作为 P50、P95。整帧包含引擎更新、单遍 `RGB565 + A4` 合成与原地模糊，以及片内双缓冲异步 ping-pong QSPI DMA 与 CPU 条带渲染的流水线重叠传输耗时。

| 240 × 536，局部更新 | 整帧 P50 | 整帧 P95 |
|---|---:|---:|
| 翻转，关闭毛玻璃 | 26.91 ms | 38.68 ms |
| 翻转，开启毛玻璃 | 26.87 ms | 41.15 ms |

采用按列透视逆映射、`RGB565 + A4` 紧凑图层、原地环状盒式模糊、背景缓存解耦自身阴影与双缓冲异步 QSPI DMA 后，开启与关闭毛玻璃的整帧中位数从最初的 155.8 ms、62.8 ms 分别降至 26.87 ms、26.91 ms。日常交互固件已恢复并完成首帧 128,640 像素传输（`44.93 ms`）。表中数据截至提交到面板，不含显示端出画延迟。[逐帧串口记录与固件 SHA-256](hardware/widget-effects.log)

用下列命令生成自动基准固件，按板级指南写入后，串口会依次输出两组带有 `sample=5`、`sample=6` 的记录。日常版本可用本页上方的常规构建命令生成。

~~~sh
python boards/waveshare-s3-amoled/build.py --profile widget-demo --effects-benchmark --offline --out target/effects-bench
~~~

## H743 动画展台

进入「图形 (Graphics)」，用底部左右箭头切换 16 种动效，点 Replay 重播。桌面可运行同一个 800×480 应用：

```sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --showcase
```

以下命令用原始触摸和固定时钟回放切页、切到 Flip 和重播，并导出桌面 RGB565 参考帧。H743 上装入增强档 `--showcase` 固件后，第二条命令通过 J-Link 注入触摸并核对 LTDC 帧缓冲。指定多个探头时用 `--serial` 选择目标。

```sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --showcase --replay apps/widget-demo/replays/landscape-motion.trace --scanout target/motion-flip.rgb565
python boards/fk743m2-iit6/jlink.py --speed 12000 --motion-gallery target/motion-flip.rgb565
```

## 三块屏幕上的同一份菜单

彩屏在「布局 → 选单」展示共享页面，U545 上电即进入该页。标题和进度条共用一行，菜单占余下高度，底部说明跟随字体测量。彩屏主题给进度条设置高度样式，进入子级时播放 260 ms 的上浮转场。窄屏显示一级，宽屏可以同时操作父、子两栏。单色后端在同一组控件上使用焦点、滚动、按压和进度弹簧。[声明与后端选择](sdk.md#跨屏菜单页面) · [OLED 实板数据](nucleo-u545re-q.md)

S3 的自动回放固件在启动时将随包的竖屏输入轨迹送入引擎。每个检查点等待整屏 RGB565 提交完成，输出 FNV-1a 摘要。用相同版本和增强配置生成桌面可执行文件，再将串口记录与桌面对照。日常固件的构建命令省略 `--menu-replay`。

```sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action build --locked --offline -- --bin liuli-widget-demo --release
python boards/waveshare-s3-amoled/build.py --profile widget-demo --menu-replay --offline
python boards/waveshare-s3-amoled/verify-menu.py --log s3-serial.log --demo target/release/liuli-widget-demo --trace apps/widget-demo/replays/portrait-menu.trace
```

2026-11-28 在 240×536 S3 上得到 8 组与桌面一致的整屏摘要。进入子菜单后，1,280 ms 的转场中间帧为 `6eb6e8f4`，1,732 ms 的停稳帧为 `05333521`。选择 75% 并返回根级后为 `8fc69f83`。记录验证到显示总线提交。

H743 的页脚显示实时采样值和编译时节点上限。横屏轨迹在首页点按「暂停」后进入菜单，桌面参考程序使用与板端一致的 800×480 展台容量规划。这样可以连同页脚一起核对整屏。桌面回放另检查菜单转场的中间帧和停稳帧。Windows 的桌面可执行文件名带 `.exe`。

```sh
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --plan-arg showcase --plan-arg 800 --plan-arg 480 --action build --locked --offline -- --bin liuli-widget-demo --release
target/release/liuli-widget-demo --showcase --size 800x480 --replay apps/widget-demo/replays/landscape-menu.trace --scanout target/h743-menu.rgb565
python boards/fk743m2-iit6/build.py --backend st-hal --profile enhanced --diagnostics --offline --out target/menu-h743
python boards/fk743m2-iit6/jlink.py --ram-writer --diagnostics --speed 1000 --flash target/menu-h743/widget-demo.bin
python boards/fk743m2-iit6/jlink.py --speed 100 --widget-samples apps/widget-demo/replays/landscape-menu.trace target/h743-menu.rgb565 --full-scanout
```

2026-11-29 在 FK743M2-IIT6 上验证了 HAL+LL 增强诊断固件。Flash 全镜像 1,246,804 B，CRC32 为 `9d080f23`。启动时识别到 GT911。自动输入进入子菜单、选择 75% 并返回根级后，实板显存与桌面参考的 768,000 字节全部一致，SHA-256 为 `5b689866e28d5549eee368e813e5632ce78059c4ea0e7b0551b82477a666d57f`。

65 节点展台的描边、位图采样、图层淡出、双缓冲修复和输入延迟实测见[图形拖动与输入延迟](hardware/frame-pipeline.md)。
