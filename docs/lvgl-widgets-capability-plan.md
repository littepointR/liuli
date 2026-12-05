# 用 LVGL Widgets Demo 验证琉璃的原生能力

以 LVGL 9.6.0 的 Profile、Analytics、Shop 为外部样本，检验一位只拿到琉璃 SDK 的开发者能否做出同类产品。一次页面验收回答“这个页面能用吗”，一次库能力验收还要回答“换一组数据、另一种字体、另一块屏，另一个应用还能用同一接口吗”。下表记录本轮已经运行的场景和剩余验收项，后文保留评估基线、完整实施计划和板测方法。[LVGL 参考提交 80ca777](https://github.com/lvgl/lvgl/tree/80ca777e37a2b176770726a02e07a6fb79ef0b39/demos/widgets) · [琉璃评估基线 56bc904](https://github.com/littepointR/liuli/tree/56bc904a35b5edc3134f0020c5ca2a47bc2eda7b) · [架构与按需成本约束](architecture.md)

## 本轮软件验收（2026-12-03）

| 阶段 | 可重复证据 | 验收范围 |
| --- | --- | --- |
| M0 参考 | [原版 C](../checks/lvgl-reference/reference.c)、[原生消费者](../apps/lvgl-widgets/examples/semantic-reference.rs)、[意图清单](../checks/lvgl-reference/intents.tsv)和[对照程序](../checks/lvgl-reference/compare.py)在 320×240、800×480、240×536 上执行同一组 22 个用户意图。 | 跨实现核对编辑、生日、图表、通知、主题和返回结果。各自的 QEMU 与主机像素另行精确比对。帧、轨迹、时刻和哈希随报告交付。 |
| M1 布局 | [独立设置表单与网格](../crates/liuli/tests/grid_tracks.rs)和[三页语言矩阵](../apps/lvgl-widgets/tests/international.rs)覆盖尺寸断点两侧、跨轨命中、RTL 及更大的字体。[商品行回放](../apps/lvgl-widgets/tests/shop_rows.rs)验证 800 像素宽窗口内的窄货架、可重排 SKU 与完整商品名称和价格。 | 64 节点 Cortex-M4 链接探针的 .bss 分别为关闭轨道 51,608 B、固定轨道 52,728 B、另开容器断点 52,824 B。固定轨道比关闭时增加 1,120 B，容器断点再增加 96 B，来自稀疏布局附加池中每槽一个指针。静态计划排除 Grid 时，两种轨道配置都为 51,608 B。复现命令为 `python3 checks/cost-probe/measure.py --grid`。 |
| M2 输入与日期 | [独立预约表](../crates/widgets/tests/appointment_date.rs)按十二年分页选年份、选月，验证闰日、上下限、取消、确认和焦点返回。[资料页](../apps/lvgl-widgets/tests/profile_edit.rs)验证系统输入与软键盘接续。[滑块消费者](../crates/widgets/tests/slider_readout.rs)用公开手柄锚点定位读数。 | 日期字段可保留原来的紧凑入口。Profile 与另一应用通过同一控件完成跳选；滑块覆盖拖出容器、取消和旋钮。 |
| M3 图表 | [独立趋势／能耗图](../crates/widgets/tests/cartesian_chart.rs)和[整页回放](../apps/lvgl-widgets/tests/readout_gestures.rs)覆盖滚动中更新数据、固定轴、端点刻度避让、长单位及不同字体的字形外伸。 | 折线、分组读数和命中共用几何。800×480 的 Analytics 和调色条在签收场景使用 170/256 条绘制命令。 |
| M4 仪表与素材 | [温控仪表消费者](../apps/lvgl-widgets/tests/thermostat.rs)和[整页不同带高回放](../apps/lvgl-widgets/tests/readout_gestures.rs)检查偏轴图片、旋转与旧针擦除。[素材工具](../apps/lvgl-widgets/tools/pack_images.py)验证资源字节及预算。 | 三件原版美术转换后占 30,126 字节，预算为 32,768。1、3、8、17 行渲染带下分别核对同一画面。 |
| M5 集成与发布 | [布局／字形矩阵](../apps/lvgl-widgets/tests/international.rs)、[页面操作](../apps/lvgl-widgets/tests/pages.rs)和[SDK 打包验收](../checks/package-sdk.py)分别从应用与公开消费者入口运行。 | 默认字体保留无堆路径。可选国际化配置支持长英文、中文、混排阿拉伯文、大字号与明暗主题。旧版 SDK 的模板源码和 manifest 可在新版离线 vendor 中重新构建。 |
| M6 目标板 | [QEMU 29 板矩阵](../tools/qemu/README.md)运行八个入口及外设/驱动验证。H743、S3 的固件运行同一个三页应用，支持按实际屏幕尺寸编译原始轨迹。U545 的 B1 轨迹覆盖双位日期、选中、跨月和退出。[交付与板测步骤](hardware/widgets-qualification.md) | 主机与模拟器可报告像素与状态，固件可报告静态资源。本轮无实体板，面板读回、总线时间、欠载、栈高水位和冷暖性能留待接板采集。 |

下文“已有／待补”记录评估起点和设计依据。本轮结果见上表及[板级验收记录](hardware/widgets-qualification.md)。

## 基线判断与范围

| 需要回答的问题 | 当前判断 | 怎样取得下一层证据 |
| --- | --- | --- |
| 能否用原生 Rust 库完成三个可操作页面？ | 技术上可行。表单、输入法、日历、标签、滚动、位图、常用图表和动画已有公开入口。 | 用已打包 SDK 建立独立消费者。允许应用组合业务界面。记录每次必须自行测量、裁剪、自绘或重做命中的原因。 |
| 能否自然表达原版的细节？ | 差距集中在跨轨布局、固定轴与滚动数据共享几何、分组读数、可配置刻度／圆形仪表。渐变面积和偏轴图片已有绘制基础，通用表达及成本仍待验证。 | 为每个差距写一个脱离 Demo 的最小消费者，例如设备趋势图、设备配置表单或转速表。同一库接口同时通过两种数据与两种尺寸。 |
| 现有桌面或板端结果能说明什么？ | 基线已有桌面和部分实板场景的回放证据，已修复 128×64 月历日期、800×480 中英文图例和两轴刻度缺画。 | 在新消费程序上重放完整交互，记录整屏和局部字形，以及同一固件、同一轨迹的资源与提交耗时。当前尚无这三个复刻页的物理板结论。 |

功能等价以可观察结果为准，例如点选第三个月能读到第三个月的值，关掉生日弹层后焦点回到生日字段。需要外观对照的区域单列字体、资源、颜色、采样时刻及允许差异。与 LVGL 采用不同字体或抗锯齿时，对齐内容、几何和完整字形。琉璃自身的软件参考与板端提交使用同一像素格式和同一资源做精确比对。[公开消费者示例](../checks/capacity-consumer) · [原始输入回放格式](replay-format.md)

## 场景与能力证据

对照版本固定为 LVGL `v9.6.0` 和琉璃 `56bc904`。表中“已有”指应用可调用具名公开接口，“组合”指应用用现有控件表达布局和业务策略，“待补”指有跨应用价值、现有接口只覆盖一部分的能力。“待验证”标出需要运行样例才能得出的结论。源码比对本身不能给出帧率、内存或真机显示结论。

**图表、坐标轴与输入**

| 参考场景 | 琉璃现有能力 | 规划判断与证据 |
| --- | --- | --- |
| Analytics 的访问量图有 12 个月份标签，按下数据点会显示轮廓和读数。 | `ChartAxisSpec` 配置范围、刻度数、横轴标签、单位和图例。`ChartCursor` 配合 `chart_index_from_x` 支持按位置选样，示例已接入拖动。 | **已有**基本选样。默认读数取第一序列。保留或释放选择属于应用策略，同一样点的多序列读数属于可复用的图表能力。[LVGL 按压绘制](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L658-L730) · [琉璃遥测图](../crates/widgets/src/charts.rs) · [示例输入](../apps/widget-demo/src/showcase.rs) |
| 固定纵轴。横轴与图形都取视口的两倍宽，同步横滚。纵轴 0–100 分 11 个刻度，每隔一个为主刻度。 | `scroll_x` 可容纳超宽内容。遥测图将轴与数据画在同一节点内，纵向刻度最多五个，横轴文字会避让邻项。 | **组合**可搭建固定区和滚动区。**待补**独立轴与绘图区共享的值域、刻度位置、屏幕与样本坐标换算，使滚动、绘制、命中对齐。[LVGL 布局与刻度](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L539-L589) · [琉璃坐标计算](../crates/widgets/src/charts.rs) · [滚动容器](../crates/core/src/view.rs) |
| 营收图每月两根柱。LVGL 用按压点索引匹配月份，再用绘制项的系列编号为该组各柱画阴影及各自数值。 | `paint_bar_chart` 支持多系列、分组与量程。分组宽度、柱宽和柱矩形在绘制函数内部计算。 | **待补**共享分组柱几何和命中结果，让应用选择“整组”或“该系列”，并在触摸、按键、旋钮间复用同一选中状态。逐柱命中是扩展需求，参考回调选择的是组索引。[LVGL 绘制回调](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L673-L730) · [琉璃分组柱](../crates/widgets/src/data.rs) |
| 折线下方颜色沿高度淡出，线段连接处保持连续。 | `paint_area_chart` 绘制曲线和填充区域，彩色路径当前给各列使用同一个混合色。`WidgetCanvas` 分别公开渐变矩形和路径绘制。 | **待补**支持区域形状与填充样式组合，或由图表层提供面积渐变策略。LVGL 示例本身也在绘制回调中拼接三角形和矩形。**待验证**带状刷新下的接缝和绘制成本。[LVGL 渐变绘制](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L600-L655) · [琉璃面积图](../crates/widgets/src/charts.rs) · [绘图原语](../crates/core/src/paint.rs) |
| Shop 月度摘要使用七个显示位置、三系列堆叠柱、六条水平分隔线，旁边有金额和增幅。 | `paint_stacked_bar_chart` 支持正值逐层累加、颜色和单色纹理。金额、日期与增幅可用普通文本和布局组合。 | **已有**堆叠主体。**待补**可与分组、堆叠柱共享的网格与轴样式。该版本 Shop 的图表事件回调为空，按压提示应以 Analytics 为依据。[LVGL 摘要图](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_shop.c#L51-L81) · [Shop 回调](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_shop.c#L246-L249) · [琉璃堆叠柱](../crates/widgets/src/charts.rs) |

**圆形仪表、分段样式与图片变换**

| 参考场景 | 琉璃现有能力 | 规划判断与证据 |
| --- | --- | --- |
| Monthly Target 的三个同心弧各有半径、色彩、数值与动画节奏，三个文字读数跟随各自指标。 | `WidgetCanvas::arc` 可以指定圆心、半径、起角、扫角、宽度和颜色。应用可用动画状态同时驱动圆弧与文字。 | **组合**数据、图例和动画。**待补**多指标共用刻度和圆心的仪表接口，避免每个应用重算轨道或刻度。[LVGL 三个指标](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L145-L201) · [读数更新](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L353-L378) · [琉璃圆弧](../crates/core/src/paint.rs) · [动画时序](../crates/core/src/animation.rs) |
| Sessions 的三个占比弧使用不同宽度。定时器根据总量重新分配角度，保留扇段间隔并更新三个读数。 | `paint_donut_chart` 支持值、颜色、名称、中心读数，环宽由整图的内径比例决定。 | **已有**普通占比环。**待补**可配置的分段宽度、间隔和环形刻度。比例数据及刷新频率由应用提供。[LVGL 分段配置](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L202-L242) · [占比更新](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L380-L434) · [琉璃圆环](../crates/widgets/src/charts.rs) |
| Network Speed 使用 10–60 值域、225° 扫角和 21 个刻度，每四个刻度为主刻度，不同速度区间有独立颜色。 | `GaugeSpec` 接受值域、值、刻度数量、直径和标签，`GaugeDial` 可设起角与有向扫角（含 360° 整环）。分段仪表可给出告警和危险起始段。 | **待补**通用线性／圆形刻度、主次刻度、值到角度映射、区段样式与指示器。速度单位和区间边界由应用定义。[LVGL 刻度与区段](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L245-L303) · [琉璃仪表](../crates/widgets/src/data.rs) · [分段仪表](../crates/widgets/src/charts.rs) |
| 速度指针图片绕源图坐标 (3, 4) 转动，尺寸变化后随仪表圆心重新定位。 | `WidgetCanvas::bitmap` 支持旋转。位图采样绕中心转动，一圈 256 步。图层的 Y 轴透视翻转和缩放是另一个接口，现有仪表用矢量线画指针。 | **组合**用矢量针或把转轴放在带透明留白的图片中心。**待补候选**为通用源图锚点和变换后的绘制边界，以便复用现有图片资产。**待验证**边缘裁剪和额外存储。[LVGL 指针锚点](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L305-L323) · [大小变化](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L436-L460) · [琉璃位图采样](../crates/core/src/bitmap.rs) · [图层变换](../crates/core/src/view.rs) |

**页面组合、输入与尺寸变化**

| 参考场景 | 琉璃现有能力 | 规划判断与证据 |
| --- | --- | --- |
| Profile、Analytics、Shop 三个标签共享外壳。可选的自动演示先滚动当前页，再切到下一页。 | `Tabs` 表达页签、激活和内容面板。`PageTransition` 提供页面过渡。 | **组合**页面顺序、演示定时和业务状态。手动切页、自动演示与滚动到末尾应分别验收。[LVGL 页签](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets.c#L68-L125) · [自动切页](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets.c#L277-L307) · [琉璃页签](../crates/widgets/src/tabs.rs) · [页面过渡](../crates/widgets/src/transition.rs) |
| 浮动调色条通过点击或焦点展开，宽度在 200 ms 内变化。选色后全局主题与两条指定图表系列一起换色。 | 主题可从种子色生成，`ChartSeries` 显式接收系列颜色，Showcase 已有换主题的页面。 | **组合**浮层、焦点、动画和配色状态。应用决定哪些系列跟随主题、哪些保留告警等语义色。**待验证**展开期间的焦点可达性。[LVGL 调色条](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets.c#L188-L275) · [琉璃种子主题](../crates/themes/src/md3.rs) · [图表系列](../crates/widgets/src/data.rs) · [Showcase 配色](../apps/widget-demo/src/showcase/themes.rs) |
| Profile 触摸文本字段时弹出键盘、缩小可视区域并把编辑框滚入。生日字段可打开月历并把选择写回。 | `ImeController`、软键盘和 `CalendarState` 提供输入及选日语义。容器负责可用空间。 | **组合**输入来源、焦点恢复、遮罩、提交和取消。**待验证**多个字段和嵌套滚动下的完整原始输入流程。[LVGL 界面联动](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c#L368-L440) · [琉璃输入法](../crates/widgets/src/ime.rs) · [琉璃月历](../crates/widgets/src/datetime.rs) |
| 参考演示以宽度 ≤320、321–719、≥720 区分三档，Shop 摘要随宽度从单栏改为分行或图文并排，仪表卡的图例位置也会变化。 | `ViewportClass` 同时考虑短边、面积和宽度。`row`、`column`、自动换行容器及 `grid` 可重排内容。 | **组合**页面断点及内容顺序。控件依据实际容器和字形测量安排图例。**待验证**宽屏里的窄卡片、语言切换、放大字号与 1bpp 图案辨识度。[LVGL 档位](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_components.c#L55-L105) · [Shop 重排](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_shop.c#L83-L145) · [仪表布局](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_analytics.c#L509-L535) · [琉璃视口档位](../crates/widgets/src/tokens.rs) · [布局接口](../crates/widgets/src/ui.rs) |

**资料表单、商品列表与主题**

| 参考场景 | 琉璃现有能力 | 规划判断与证据 |
| --- | --- | --- |
| Profile 输入用户名或密码，触摸后出现键盘，结束时收起。 | 固定容量 UTF-8 编辑器可掩码显示密码，已有软键盘、组合输入、选择和焦点路由。 | **已有＋待验证**。依次打开两个字段、滚动、取消组合、用物理键盘直接输入。观察键盘是否挡住插入点、迟到的提交是否写错字段。若需每个页面手算遮挡区或焦点，抽成控件库编辑会话或引擎的可视区域语义。[LVGL Profile](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c#L108-L165) · [琉璃 IME](../crates/widgets/src/ime.rs) · [输入回放](../host/sim/tests/preview.rs) |
| Profile 还有性别下拉、两项独立开关、可用和禁用按钮。密码提示写有最短长度，原版在这里设置了占位文字。 | `dropdown`、`toggle`、按钮、禁用态与焦点路由已有公开入口。 | **已有＋组合**。验证打开下拉后返回、选中项回填、开关互不影响、禁用按钮不触发。业务校验和动作由消费程序定义。[LVGL 表单](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c#L76-L162) · [琉璃表单控件](../crates/widgets/src/ui.rs) |
| 原版生日字段收到指针焦点才打开月历，可用年月下拉，点日期回填并关闭。 | 月历支持选中日、今天、范围、星期起点、RTL。另有日期滚筒、下拉与通用模态。 | **组合**字段、弹层、月历、确定／取消、焦点返回。按键和旋钮也能发起选日是琉璃自身的输入要求。年月快速跳转需要组合验证。任意日期集合高亮属于 LVGL 日历库扩展，原版生日页没有使用。单列后续需求。用预约日期消费者判定哪些协调应公开复用。[生日回调](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c#L407-L435) · [CalendarState](../crates/widgets/src/datetime.rs) · [浮层](../crates/widgets/src/overlays.rs) |
| 大屏头像跨五行、简介跨四列。小屏切换分组顺序。商品行图片与两行名称／分类、价格对齐。 | 现有 Grid 按列数和等宽单元格顺序排布。行列组合可实现单张商品卡。 | **待补**可组合的轨道尺寸与子项放置、跨行跨列、跨轨内容测量。参考断点是该页面的产品策略。窄容器里的控件要按分配给自己的宽度布局。以同一配置表单和商品卡分别验证。[Profile 放置规则](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c#L180-L206) · [Shop 商品行](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_shop.c#L214-L242) · [布局算法](../crates/core/src/layout.rs) |
| Shop 商品行带图片、分类、价格。通知列表含已选、禁用和已选且禁用。 | 位图与自定义内容虚拟列表已有公开入口，按钮和复选框可组合。 | **组合**应用数据、币种格式、商品行与通知选项。验收切换前后的选择、禁用状态的点击／焦点行为，放大字号时价格保持可读。验证加载资源和列表复用过程。通用资源导入能力在资产实验中单独评估。[Shop 实现](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_shop.c) · [虚拟列表](../crates/widgets/src/lib.rs) · [位图实例](../apps/widget-demo/src/showcase/graphics.rs) |
| Profile 拖动滑块时显示与滑块位置联动的值。换主题后文字、禁用态与覆盖层仍可辨。 | 有滑块、部件样式、锚定浮层及主题令牌。 | **待验证**按压、拖出后取消、键盘微调、旋钮确认和布局变化时，气泡是否可从公开接口跟随滑块手柄。若只能重算手柄坐标，公开部件锚点或几何查询，同样用于图表工具提示。样例里的具体经验值和措辞由应用决定。[Profile 滑块](https://github.com/lvgl/lvgl/blob/v9.6.0/demos/widgets/lv_demo_widgets_profile.c) · [控件](../crates/widgets/src/controls.rs) · [部件样式](../crates/widgets/src/tokens.rs) · [锚定浮层](../crates/widgets/src/overlays.rs) |

## 分层补齐与交付次序

每一项先做一个只使用公开 API 的失败样例，再确定改动层次。已有 API 能自然表达的行为进入消费者与回放。两个产品需要相同的选择、取消、测量或命中语义时，在控件库实现。多个控件都要重做约束求解、坐标变换或焦点恢复时，在引擎实现。暂定的接口以语义描述，实施时先写调用示例再冻结接口。复刻应用只持有资料、商品、选项、演示数据、页面顺序及产品策略。[琉璃架构约束](architecture.md)

| 阶段与优先级 | 工作与实施层 | 独立验证和完成条件 |
| --- | --- | --- |
| M0 基线，先做 | **验收工具与独立消费包**。按锁定提交构建上游参考程序，启用 Widgets Demo。记录模拟器和渲染配置、字体、图片来源、尺寸、主题、时钟、数据种子与输入。每页建立状态清单，截取首次进入、编辑中、滚动中、按下、取消、切页返回。琉璃消费者先用现有 API 拼出最薄的样例，将自绘、手算坐标和借用私有 API 的位置记录为对应能力的候选缺口。 | 交付参考图、输入事件与语义意图、指标表、已知差异和可复跑命令。上游与琉璃各自保存原始输入，尺寸不同时由意图派生坐标。任何一项标“已有”须有公开入口，标“通过”须有独立运行证据。 |
| M1 布局与文字，优先补齐 | **引擎**保留现有等宽 Grid。扩展固定／内容／比例轨道、明确行列位置和跨度。先测单格，再分配跨格最小尺寸与剩余空间，定义不足时的收缩／滚动及像素余数归属。布局、裁剪、焦点、命中共用最终矩形。**控件库**使用分配给控件的空间和实际字体度量决定文本、图例、标题的呈现，复用现有月历、图表字形回归。页面自行声明断点和排列顺序。 | 独立配置表单和图文清单分别验证跨行与跨列。覆盖多语言、非整除宽度、滚动后点按、RTL，以及大屏嵌窄卡。旧 Grid 的原始接口和布局用例继续通过。 |
| M2 表单、输入与浮层，可与 M1 的独立测例并行 | **控件库**将生日字段、月历和年月选择做成可独立使用的日期字段组合。先用已有模态、键盘、编辑器构造完整事务，明确提交、取消、恢复焦点与日期范围。密码掩码、预编辑显示、输入设备切换沿用现有能力并给出行为测试。遇到嵌套滚动或系统键盘遮挡时，先验证现有焦点滚入、覆层和输入取消，再决定是否补通用可视区域通知。 | Profile 与独立预约表单共用日期组合。触摸、键盘、旋钮可完成选日。依次测试越月、闰日、范围首尾、取消不写回、确认只写一次、返回后继续编辑。密码用混合 UTF-8、组合提交、退格和取消测试。预编辑是否可见作为显式产品策略。 |
| M3 坐标轴、图表和选点，依赖 M0 的基准 | **控件库**将值域、主次刻度、格式、绘图区、滚动偏移、样本到屏幕及反向换算放在同一套几何中。折线、分组柱、堆叠柱和独立轴共用。支持固定纵轴配滚动横轴。公开“组／样本／系列”的选择和读数锚点，使应用能决定按住显示、释放消失或锁定选择。轴标签根据字形和冲突规则取舍，说明端点保留策略。 | 无关消费者分别构建传感器趋势图和双系列能耗柱图。先滚半屏再按柱。检查固定轴、柱中心、标签与读数同位。在同一组柱上分别短按、横拖越过滚动阈值、拖出及取消。父滚动接管后不得提交选组，滚动停止后再次短按应命中屏幕上那一组。对首末点、空／单点／常数数据、正负值支持边界、窄图、长单位和放大字体做覆盖。三页集成前先通过公开 API 的像素与命中断言。 |
| M4 刻度仪表、填充与资源，可与 M2 并行 | **控件库**实现值域到角度、主次刻度、独立分段笔宽和颜色、多轨道、文字及指针的组合。三种官方仪表和独立温控表各自提供配置。**渲染层**用单独探针验证位图局部旋转中心与填充区域渐变。比较现有图元组合、透明留边及新原语的 Flash、条带接缝、脏区和每帧工作量，补充确有复用价值的最小原语。**工具层**打包头像、商品图、指针和字体，记录像素格式、转换参数、字库覆盖和包大小。 | 校验量程首、中、末、非中心针轴、半径改变、三区配色和不同线宽，增量重绘应擦净旧针。面积填充跨两条以上渲染带连续。普通圆环／仪表消费者沿用旧入口。缺图、缺字和超出资产预算的情况给出可复现的构建诊断。 |
| M5 场景集成和对抗性回放，依赖 M1–M4 | **独立 SDK 消费者**组装三页。交付页面之外再提供可重新排列的商品行、编辑日期字段、趋势／分组柱图和不同量程的仪表。全局调色条切换主题与指定系列颜色，自动演示和用户操作拥有明确的接管顺序。逐项审查应用中的临时绘制、重复的坐标与特殊字号修正，按前述职责收回公共能力。 | 将同一组组件放进另一种布局、换语言与字号、改变数据顺序、切输入设备。通过外部包从版本号安装和运行，用索引列出“场景 → 公共 API → 独立消费者 → 回放 → 截图／指标”。任何仍靠页面坐标特判的项都记录为未完成并回到负责阶段。 |
| M6 目标板和发布成本，每个阶段采样，集成后签收 | **板级支持与 SDK**在 H743、S3、U545 适用场景按下节采集，按默认、启用相应功能、增强配置比较。CI 执行离线消费、主机回放和交叉编译。实体板跑同一版本的固件与轨迹。 | 交付镜像／资源摘要、整屏或区域像素结果、各阶段耗时、内存分类以及与基线的差值。板卡尚未可用的行保持“待实板”。每个缺口有责任模块、失败证据和关闭条件。 |

### 优先级与接口边界

| 优先级 | 交付判据 |
| --- | --- |
| P0 项目签收项 | 三页中的实际行为都有原始输入与可见结果。跨轨布局、固定轴横滚选组、分段刻度、日期编辑与焦点恢复各有一个与 Demo 无关的消费者。三页都组成后，旧应用继续运行，默认配置和目标板分别通过约定门槛。 |
| P1 需实验决定是否新增接口 | 偏轴位图、区域渐变、手柄锚点、通用键盘遮挡通知。可见行为仍按 P0 验收。已有公开组合覆盖两个消费者、且通过资源预算，就交付示例和测试。如需抄写相同的坐标、裁剪或事件逻辑，收回到相应模块后再签收。 |
| P2 扩展边界 | 任意日期集合、多数据序列的逐柱命中、大规模商品列表。登记动机、适用范围与失败样例，单独排期。它们不影响 LVGL 9.6.0 三页功能等价的判断。 |

Grid 的公开契约要说明轨道容量上限、越界跨度和空间不足时的结果。测试从零子项到容量边界及超额一项，失败后下一帧仍能按原布局工作。图表先约定样本索引、视口位置与屏幕坐标的转换，以及空数据或重复像素位置的命中结果。刻度的值域和格式可在 M3、M4 共用，屏幕横坐标与圆弧角度分别由各自几何计算。先由两个外部消费者检验这条边界，再决定共享类型。默认配置的存储与栈预算沿用仓库门禁，各阶段把新旧 SDK 用同工具链、特性与数据构建对比。[容量约束](capacity.md) · [板级成本门禁](../checks/cost-probe/measure.py)

### 先验证再决定是否扩充的能力

- **滑块读数浮层**。锚定到滑块手柄，拖出卡片、滚动页面、切到旋钮后继续观察。如果现有部件查询已经给出稳定锚点，只需文档和消费者覆盖。只有应用必须重复手柄几何时才推广通用锚点接口。[浮层接口](../crates/widgets/src/overlays.rs) · [几何与焦点回放](../apps/widget-demo/tests/geometry.rs)
- **字体、方向和资源**。分别验证基础位图字体与增强塑形。RTL 布局镜像、数字／币种双向文本、插入点命中各有独立判定。128×64 默认等宽 ASCII 字库和带 CJK 字形的配置分别记录。已有位图采样、尺寸适配与字体打包。对非对称图片建立“源图 → 打包 → 目标板采样”探针，缺少通用导入步骤时再补工具。[位图适配](../crates/core/src/bitmap.rs) · [字体工具](../tools/fontpack/src/project.rs) · [RTL 与变换回归](../crates/liuli/tests/layout_rtl_and_transforms.rs) · [单色字体说明](nucleo-u545re-q.md)
- **可扩展性边界**。多日高亮、逐根柱命中和千行商品列表可作为第二消费者的扩展探针。分别记录原版的单日选择、整组选中和五个商品行已经满足的行为。是否进入稳定 API 取决于独立用例和可裁剪成本。[LVGL 公开月历 API](https://github.com/lvgl/lvgl/blob/v9.6.0/include/lvgl/widgets/lv_calendar.h#L118) · [公开消费包](../checks/capacity-consumer)

## 验收矩阵与测量方法

| 维度 | 代表性组合 | 可核查的通过条件 |
| --- | --- | --- |
| 容器与屏幕 | 桌面 800×480、320×240、240×536。宽度 319/320/321、719/720/721。宽屏里再嵌窄卡片。128×64 单色只检验适合该尺寸的控件和导航。 | 页面断点处无丢项。控件可在自己的约束内重新排布。无意外重叠、负尺寸或不可达操作。滚动后命中与所见对象一致，记录焦点顺序。 |
| 字形、颜色与主题 | 中文、英文长标签、阿拉伯文混排。以基线 Small12 字体槽的实际行高及替换后的较大字体测量。覆盖暗／亮主题、单色与反显。 | 对图例、轴端、选中日期、密码框、商品价格逐字核对。将每个应完整的字形与同一字体和光栅配置、足够大画布上的参考掩码逐像素比对，同时检查反显背景和笔画。允许省略的标签验证省略策略和首末刻度。单色采用轮廓、纹理或选中反显区分系列。截图保存完整控件边缘。 |
| 输入与焦点 | 坐标点击、拖动与释放、滚轮、按键、旋钮、单键。在键盘弹起、滚动进行中、模态切换和输入设备切换时重复。 | 每次提交一次，取消不改已提交业务值。释放后没有遗留捕获。关闭浮层后回到正确焦点。按键和旋钮可以完成同一意图。断言业务状态、命中目标、可见像素与等待唤醒状态。 |
| 动画与局部更新 | 三个不同周期的圆环、指针极值与中间帧、快速主题切换、滚动中改数据、暂停和恢复。 | 冻结时钟，在开始、中间、结束及停止后比较增量与全量参考帧。旧指针、旧读数和阴影无残留。应静止的页面不持续唤醒。动态页面记录每次唤醒原因。 |
| 外部包与资源 | 从离线 SDK 解包，只依赖发布的 crate、工具和资产。覆盖无默认特性、正常配置、增强配置。缺字、资产超预算和容量不足分别测试。 | 原版复刻消费者和第二消费者在公共接口上构建。上一版发布 SDK 的独立示例保持源码不变，在新包中重新编译并运行。基础固件维持约定的无堆路径。为可选功能记录开启增量，关闭后同工具链核对符号、每节点字节、静态 RAM、栈及空闲唤醒，执行现有预算门禁。超限须给出具体差值和归因后再签收。 |
| 失败定位 | 每条轨迹保存帧序、时间、输入目标、布局框／裁剪框、字体和实际像素。先桌面，再与相同资源的板端核对。 | 控件内裁剪、父滚动裁剪、文本测量、样本坐标映射和板端刷新能分别定位。每个已关闭的库缺口都有能在旧实现失败的回归，更新参考图时保留原因。 |

继承现有工具作为验收入口。精确像素针对相同的琉璃光栅化配置。与 LVGL 的跨实现比较针对对应区域、可读性、几何和交互结果。字体不同导致的像素差另存，避免用整屏相似度掩盖个别数字缺笔。[公开控件字形回归](../crates/widgets/tests/mono_ux_regressions.rs) · [Widget Demo 图例与两轴回放](../apps/widget-demo/tests/overflow_replay.rs) · [OLED 日期回放](../apps/mono-demo/tests/mono_showcase.rs) · [引擎输入档位测试](../crates/liuli/tests/input_profiles.rs)

### 实体板门槛

| 目标 | 仓库已有证据 | 此项目新增的同版验收 |
| --- | --- | --- |
| H743，800×480 彩屏 | 已有带 J-Link 的整屏读回、ST／Embassy 后端及密集拖动回放。既有密集轨迹门槛为入队迟到最多 4 ms、移动到 BSP 提交 P95 最多 100 ms。该门槛属于指定轨迹。[帧流水线](hardware/frame-pipeline.md) · [板端记录](hardware/fk743-widget-demo.md) | 选生日、拖分组柱、滚图、旋针、调色各取停稳帧和中间帧。比对扫描缓冲与桌面 RGB565。保留原密集轨迹门槛。为新轨迹在 M0 固定样本数、帧预算和可接受回归，再报告 P50/P95、像素数、LTDC 欠载及交换时间。 |
| ESP32-S3，240×536 彩屏 | 已有软件注入、含 QSPI 的提交计时和整屏校验。历史中文列表、编辑或菜单的 P95 只作为对应原轨迹的参考。[资格记录](qualification.md) · [S3 回放](waveshare-s3.md) | 竖屏重排、软键盘挤占、金额换行、图例收缩、图表滚动及调色。相同板卡、频率、缓存与资源采集模型／布局、CPU 栅格、DMA 等待／QSPI、提交总时长和传输字节，区分冷启动与预热。 |
| U545，128×64 SSD1306 | 已有单键 B1 轨迹和 I²C 提交后 8,192 像素比较。精简单色菜单和完整 mono-showcase 各有独立容量数字。[板端说明](nucleo-u545re-q.md) · [验收脚本](../boards/nucleo-u545re-q/verify_showcase.py) | 保留可读的日期、系列标识和关键数值，允许分页切换。验证滚到月底、双位数、反显、单键选中和退出。采集整屏、I²C 错误和传输字节、静态 RAM 和实测栈高水位。三页彩色同屏布局不作为此板验收项。 |

各板一起交付提交与固件哈希、板卡和后端、尺寸、工具链、构建特性、字体与图片摘要、随机种子、原始轨迹和重复次数。资源报告分别记录 Flash 镜像／段大小、静态 RAM、任务栈预留与高水位、堆／PSRAM 峰值、图层和条带。性能报告分别记录输入入队、提交、总线、帧间隔。实际触碰到出光的延迟需要独立光学测量。基线的 11 项 CI 已扩展为 14 项作业，覆盖工作区、桌面 SDK、29 板 QEMU 矩阵及 ARM/ESP32-S3 固件构建，实体板的报告应另附。[CI 定义](../.github/workflows/ci.yml) · [容量计划](capacity.md) · [板级成本门禁](../checks/cost-probe/measure.py) · [栈门禁](../checks/audit-stack.ps1)

### 执行入口与交付件

现有基线可在仓库根目录运行以下命令。SDK 打包、浏览器本地服务和实板工具使用仓库各自文档里的依赖及参数。后续实现需要给新独立消费者补上它自己的构建与回放入口。[现有 SDK 构建流程](sdk.md) · [独立浏览器消费者](../checks/web-host/check.py)

```sh
cargo test --locked -p liuli-widgets --all-features --test mono_ux_regressions --test expanded_widgets --test text_overflow_regressions
cargo test --locked -p liuli-mono-demo --test mono_showcase
cargo test --locked -p liuli-widget-demo --features desktop,enhanced --test overflow_replay
python3 tools/build-ui.py --locked --offline --plan-only --plan-aux --app apps/widget-demo/Cargo.toml --plan-arg showcase --plan-arg 800 --plan-arg 480
cargo test --locked --workspace --all-features --release
```

每项能力的跟踪记录分别记录参考行为、复现条件、基线结果、使用的公共接口、自行补写的逻辑、责任层、第二消费者、像素／状态断言、开启与关闭的成本、对应提交及证据文件。没有实体板数据的项区分“编译通过”“软件回放通过”“板端提交通过”。新性能指标先锁定比较条件和目标，再开始优化。避免从一张成功截图直接推断所有屏幕都通过。

**首批开展三个实验**，依次验证可跨行列且会重排的资料卡、固定纵轴且能横滚选组的营收图、非中心指针的分段速度表。它们分别检验布局、绘制与命中是否共享几何、资源变换与局部刷新。三项独立消费者通过后再拼三页，用 Profile 的编辑会话和 Shop 的窄屏列表检验组合成本。结项交付能力差异表、稳定公共接口与示例、脱离仓库可运行的 SDK 消费者、可重复的 CI 与实板记录，以及仍待解决的差异。
