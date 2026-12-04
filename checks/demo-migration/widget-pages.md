# Catalog、Showcase 和共用菜单

这些页面共用一条提交路径。事件通过 `Field::set` 写入标量，已有 `on_action` 或 `on_pointer` 的状态对象通过 `Field::edit` 原地处理事件。后者保留手势捕获等内部状态，返回值决定是否发布视觉变化。每个已挂载的叶声明自己读取的字段。一个字段影响多个叶时，提交先验证整组新绘制命令。

例如 Showcase 的旋钮 710 同时显示刻度和中心文字。它与刻度滑块 712、数值编辑器 713、进度条 319 共享一个 `Level`。事件只写一次模型。在旋钮声明后挂载下面的输出，另三个控件各自声明对同一字段的读取。

```rust
const DIAL: Output = output!(
    reading(NodeKind::Custom),
    [v = ControlField::Level.source()], v, "{}", v
);
r.bind_output(Key(710), values, &DIAL)?;
```

已有状态对象可通过借用输出提供更多数据。Showcase 的双滑块直接引用范围状态，用视觉修订号触发原来的画笔，再同步当前滑块索引。原始触摸事件仍进入 `RangeSliderState::on_pointer`。改变命令数、换行、改变可见窗口或启动需要重新协调的动画时，引擎完整提交。

```rust
const RANGE: Output = output!(
    widget(NodeKind::Custom), [ref s = ControlField::Range.source()],
    LeafUpdate::new()
        .revision(s.revision())
        .segment(Some(s.active_segment()))
);
```

## Studio / Catalog

| 页面 | 已挂载的稳定读者 | 触发完整提交的操作 |
| --- | --- | --- |
| Home / Deck | 已载入磁带的时间、进度、缩略图，传输按钮文案，波形的位置与淡入幅度，输入名/增益，最近的 cue | 换带、导航或主题变化。点击播放会启动淡入，后续时钟分别报告已播放秒数、幅度和播放结束 |
| Inputs / Mixer | 增益文字和滑块，cue 次数和图章文字 | cue 开关联动按钮的 enabled 与禁用样式 |
| Data / Line check | 横屏侧栏读取同一播放时钟 | 新采样同时写原生 sparkline 的样本池、峰值计和文字，整组完整提交 |
| Choices / Input routing | Trim 页的增益文字与数值编辑器 | 标签切换替换下方内容，输入源切换修改 selector 的选中样式 |
| Feedback / Recording | 录音增益文字、滑块和横屏侧栏 | 录音开始或完成替换可见按钮，采样刷新历史，保存弹窗、toast 的挂载/移除 |
| List / Tape library | 横屏磁带预览时间、进度和图像 | 滚动虚拟窗口、改变选中磁带或录音列表 |
| Icons / Cue stamps | 横屏磁带侧栏，图章被 Mixer 和 Home 的业务读者使用 | 更换图章会同时更换两个按钮的产品变体和当前图章文字 |
| Image / Deck artwork | 当前画布和预览侧栏共用 angle/scale/alpha。两个滑块及各自的说明只订阅相应数值 | 文字宽度或命令结构超出原空间。实测 100% 到 72% 完整重建，接下来的三个两位数变化均局部提交 |
| Text / Session notes | 固定尺寸的编辑画布订阅编辑器视觉修订号 | gamma 更换影响主题和字形，room tone 同时影响 toggle、删除线和下划线 |
| Depth / Tape sleeve | 横屏侧栏 | 形状、投影、玻璃合成、全局主题和焦点样式，深度动画注册和推进 |
| Motion / Fade preview | 横屏侧栏 | 切换或重置补间、播放状态、持续时间及其选中样式 |

## Showcase

| 页面 | 已挂载的稳定读者 | 触发完整提交的操作 |
| --- | --- | --- |
| Overview | spinner 的独立时钟、遥测图光标、图表方式。光标移动只改变曲线图的画笔输入 | 遥测采样同时改变原生 sparkline、两组序列、文字和量规。曲线动画推进、图表模式导致绘制拓扑变化时完整提交 |
| Themes | Mono、Liuli、MD1 的命中计数，Liuli/MD1 的按钮 checked，MD3 芯片的 checked 和文字 | Mono 选中态更换整个按钮变体。种子、主题、显示模式、覆盖层及入场动画完整重建。未显示计数或选中状态的皮肤只改业务值 |
| Controls | 操作状态文字、两个 radio、旋钮的数值和文字、刻度滑块、数值编辑器和进度条 | 预设还改变 selector 选中样式。高对比度修改卡片边框，图标按钮更换图标，badge 确认会开启弹窗 |
| Views / List & snap | 滚动位置使用已有控件滚动策略 | 新虚拟行进出、行选中和跳转、分页吸附与过渡 |
| Views / Menu | 根及一级菜单可由页标题和仪表读取 level | 预设面板的勾选项会增减图标命令，父级分栏也可能同时显示。换色重设控件整组色板，导航或滚动替换可见行 |
| Views / Coordinated scroll | 按控件已有的指针、惯性和回弹时钟采样 | 吸顶高度、下拉指示器、滑动卡片和上下边缘光晕共同变化 |
| Views / Table & flex / HMI | 表格、向导、树和软键读取各自的业务选中态 | 更换行、向导步骤修改多个派生样式，展开树改变节点，flex 对齐重新排列子节点并协调位移动画 |
| Inputs / Keyboard | 已有 IME 控制器按序消费输入 | 预编辑、候选、键盘布局和复杂文字 shaping 同时更新，适配新尺寸后重算输入域 |
| Inputs / Pickers | 日期与时间等滚轮继续使用控件自己的手势和动画目标 | 下拉层、滚轮条目、滚动和换行编辑器可能改变内容布局或多通道动画 |
| Inputs / Structured | spin、IPv4、重复星期、双滑块分别订阅自己的 revision 和活动段，色温控件订阅 Kelvin | 日期和时间控件按列写入独立的动画目标；命令数、有效滚动空间或输入焦点的变化按框架验证结果完整提交 |
| Graphics / Motion | 位图画布读取旋转、缩放和位置；指示器开关和仪表共用状态，页面动效选择按钮只更新文案 | 开关玻璃改变合成层，切换局部动效或全局节奏更改动画通道，过渡预览按动画时间推进 |
| 共用外壳 | H743 Studio 与 Showcase 固件直接使用同一个应用类型 | 标签、语言、视口、主题、模态框、抽屉、贴边弹层、页面过渡改变展示结构 |

U545 共用菜单走 `MonoPage` 直接绘制。板端保存上次呈现的 level；产品通过共用布局提供变动的标题和仪表键。两位数改为两位数时只重绘变动值，菜单行仍按本次输入重绘，仪表弹簧按自己的时钟推进。标题实际测量宽度改变时重新安排布局。公开消费者测试给静态页脚添加读取计数，等宽更新为零，跨宽更新会重新读取页脚。板端包装回放按 17 帧导航、选择和时钟操作逐字节比较完整 OLED 画面。
