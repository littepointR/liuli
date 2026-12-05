# 琉璃嵌入式界面引擎

:::lead
纯安全零堆的嵌入式保留树界面引擎，一套声明适配百二十八像素单色微屏与八百宽工业真彩屏。
:::

:::playground hero-showcase

:::cards
@item 99 KB 极简闪存 | 最小裁剪
关闭阴影与矢量扩展并将节点精简至两个后，微控制器最小固件镜像不足百千字节，静态内存低至三千字节。
@item 零数据段启动 | 原地就绪
引擎静态存储区全量全零静置于未初始化内存段，上电无需从闪存搬运初始化副本。
@item 全程零动态堆 | 确定性内存
无垃圾回收与堆碎片风险，八行条带刷屏缓冲与双棵保留树均在编译期静态锁死容量边界。
@item 静止零周期唤醒 | 按需休眠
页面静止且无未决动效与定时器时返回事件等待态，处理器直接深度睡眠直到下次硬件中断。
:::

## 按角色快速进入

:::bento
@card 五分钟桌面跑通 | getting-started/desktop.md | 桌面预览 | 无需开发板，直接运行桌面模拟窗口、查看脏区重绘并执行像素回归
@card 页面 DSL 与数据绑定 | features/page-dsl.md | 声明式语法 | 用嵌套页面、字段订阅、槽位与分组交互路由编写零解释器界面
@card 裸机芯片点亮骨架 | getting-started/mcu.md | 硬件点亮 | 获取静态存储声明、同步刷屏接口与按需休眠事件循环最小工程结构
@card 探索二十类控件图鉴 | widgets/index.md | 实屏沙盒 | 每类控件配备七种真实面板光学预览、专有属性说明与可复制接入范例
@card 按需裁剪与容量推演 | features/footprint.md | 预算控制 | 实时估算节点数与缓存上限，掌握只为你启用的特性付费的链接原则
:::

## 分层与协同架构

<svg class="arch-svg" viewBox="0 0 760 220" xmlns="http://www.w3.org/2000/svg">
  <rect x="8" y="8" width="744" height="204" rx="14" fill="var(--bg-elev)" stroke="var(--border)"/>
  <g font-family="Segoe UI, sans-serif" font-size="13" text-anchor="middle">
    <rect x="28" y="26" width="210" height="46" rx="10" fill="var(--bg-soft)" stroke="var(--celadon)"/>
    <text x="133" y="47" fill="var(--celadon)" font-weight="700">控件库层</text>
    <text x="133" y="63" fill="var(--text-muted)" font-size="11">主题 · 软键盘 · 图表 · 菜单 · 弹层</text>

    <rect x="266" y="26" width="210" height="46" rx="10" fill="var(--bg-soft)" stroke="var(--accent)"/>
    <text x="371" y="47" fill="var(--accent)" font-weight="700">增强扩展层 (可选)</text>
    <text x="371" y="63" fill="var(--text-muted)" font-size="11">矢量多语混排 · 双向手势识别</text>

    <rect x="504" y="26" width="228" height="46" rx="10" fill="var(--bg-soft)" stroke="var(--border)"/>
    <text x="618" y="47" fill="var(--text)" font-weight="700">业务应用层</text>
    <text x="618" y="63" fill="var(--text-muted)" font-size="11">状态模型 · 更新 · 视图 · 动作分发</text>

    <rect x="148" y="96" width="464" height="42" rx="10" fill="var(--celadon-soft)" stroke="var(--celadon)"/>
    <text x="380" y="114" fill="var(--text)" font-weight="700">核心事务引擎 (双树隔离 · 原地存储 · 传输忙锁 · 按需休眠)</text>
    <text x="380" y="129" fill="var(--text-muted)" font-size="11">防回绕时钟 · 触摸差分追踪 · 页面焦点记忆</text>

    <rect x="28" y="156" width="224" height="42" rx="10" fill="var(--bg-soft)" stroke="var(--border)"/>
    <text x="140" y="174" fill="var(--text)" font-weight="700">保留树与布局</text>
    <text x="140" y="189" fill="var(--text-muted)" font-size="11">弹性排版 · 脏区比对 · 多语字典</text>

    <rect x="268" y="156" width="224" height="42" rx="10" fill="var(--bg-soft)" stroke="var(--border)"/>
    <text x="380" y="174" fill="var(--text)" font-weight="700">字体与流式缓存</text>
    <text x="380" y="189" fill="var(--text-muted)" font-size="11">四阶抗锯齿位图 · 分块零读盘缓存</text>

    <rect x="508" y="156" width="224" height="42" rx="10" fill="var(--bg-soft)" stroke="var(--border)"/>
    <text x="620" y="174" fill="var(--text)" font-weight="700">条带与面板驱动</text>
    <text x="620" y="189" fill="var(--text-muted)" font-size="11">八行光栅 · 双缓冲传输 · 单色直出</text>
  </g>
</svg>

## 实证与专项归档

- 规范与审计：[架构与裁剪要求](../architecture.md) · [框架契约](../framework-contract.md) · [可定制性链接探针审计](../customization-cost-audit.md) · [硬件验收实录](../qualification.md)
- 专项工具规范：[容量推导指南](../capacity.md) · [图层内存与块池](../layer-memory.md) · [LF4 字体格式](../font-format.md) · [Trace 回放规范](../replay-format.md) · [Figma 离线协同](../figma-workflow.md)
- 参考开发板与仿真：[FK743M2-IIT6 (STM32H743)](../fk743m2-iit6.md) · [Waveshare ESP32-S3](../waveshare-s3.md) · [NUCLEO-U545RE-Q (1bpp OLED)](../nucleo-u545re-q.md) · [QEMU 29 板矩阵](../../tools/qemu/README.md)
