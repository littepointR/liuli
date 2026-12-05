# 控件选型地图

:::lead
按交互方式与屏幕特性定位所需组件，每页均提供七种面板实屏演示、专有属性说明、页面 DSL 语法与真实可运行接入实例。
:::

<input type="search" class="inline-filter" data-filter-input placeholder="输入关键字筛选控件（例如：旋钮、OLED、日期、二维码、虚拟列表、抽屉）..." />

:::playground widget-finder

> 尚未熟悉嵌套页声明、字段绑定与槽位语法？先阅读 [页面 DSL 与数据绑定总览](../features/page-dsl.md)。

## 基础与选择

:::bento
@card 按钮与角标 | button.md | 6 语义变体 | 含按压水波纹、禁用过滤与告警计数角标
@card 开关与选择控件 | switch-checkbox.md | 1至3节点 | 整行滑动开关、复选框、单选圆钮与互斥按钮组
@card 滑块与区间控制 | slider.md | 横轴锁定 | 连续、刻度、双向阈值区间及冷暖色温条
@card 弧形旋钮 | arc-knob.md | 270° 圆盘 | 底部防跳死区与纯整数角度解算，增益调节首选
@card 下拉与滚筒选择 | dropdown-roller.md | 防裁切浮层 | 锚定自动翻转下拉菜单与首尾循环滚筒
:::

## 数值、日期与文本

:::bento
@card 定点小数框 | spinbox.md | 零浮点微调 | 逐位十进制精度光标、前后缀及窄屏简略模式
@card 分段安全与协议输入 | segmented-inputs.md | 独立分段 | 安全密码、点分网段与多半字节十六进制寄存器调试
@card 日期与时间选择器 | datetime-picker.md | 高度自适应 | 宽屏三列滚筒与微屏内联切换，内置平闰年历法
@card 月视图日历 | calendar.md | 六行七列 | 起止范围限制、今日标注与单旋钮跨月游走
@card 文本框与中文输入法 | textbox-ime.md | 拼音 / 九宫格 | 定长单多行编辑、密码掩码与离线中文输入法
@card 富文本混排 | rich-text.md | 片段排版 | 行内多字号、胶囊徽章、矢量图标与超链接命中
:::

## 仪表、图表与表格

:::bento
@card 仪表盘与加载圈 | gauge-progress.md | 指针与分段 | 两百七十度圆盘、分段告警弧、进度条与加载动画
@card 遥测与数据图表 | chart.md | 单色自动纹理 | 多线趋势、报警阈值带、柱状图、排行条与环形图
@card 示波器与状态矩阵 | waveform-grid.md | 环形缓冲 | 高刷示波峰值线、音平电平条与电芯温区热力阵
@card 表格与千条虚化列表 | table-list.md | 固定窗口槽位 | 结构化多列表格与流畅滚动千条日志的虚化视口
:::

## 导航、HMI 与弹层

:::bento
@card 标签页与页面路由栈 | tabs-navigator.md | 页面记忆 | 懒建造多页标签、跨页焦点与滚动偏移自动还原
@card 虚拟树形菜单 | menu.md | 单双栏切换 | 常量闪存存储树结构，支持微屏单色缓冲直出
@card 工业表单与向导横幅 | hmi.md | 工业高频件 | 报错设置行、折叠头、导引线层级树、步骤与硬键栏
@card 弹层与弹簧抽屉 | overlays.md | 弹簧多档位 | 上拉手势抽屉、断点侧栏、锚定气泡、确认模态与轻提示
@card 离线二维码 | qrcode.md | 片上编码 | 版本一至四防反色静区渲染与横向指令合并优化
:::
