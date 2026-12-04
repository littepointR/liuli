# 编辑、IME 与 SDK 消费者

原始输入按录制顺序分别交给两个独立的应用实例。共享宿主的 `compare_rebuilt_trace` 在参考实例处理一条记录后调用 `commit_view` 和全屏重绘，再逐像素比较两张画面。两份实例各执行一次业务输入。参考重绘不会重复分发输入或计时器。返回数组中的每一项表示该输入前后是否仍使用同一棵已提交的树。单独报告的 painter 或 formatter 调用数来自相应消费者。

| 入口 | 稳定更新与结构变化 | 验收 |
|---|---|---|
| Alarms editor | 固定区域直接绘制 TextField 拥有的字形位图。用已存在的视觉 revision 标记变化。输入处理直接接受借用的 `TextInput` | A→B 的预编辑复用原树。重复发送同一预编辑时，字形缓存访问为 0，位图地址保持不变。光标已隐藏时会恢复可见。连续合成、提交与退格的完整画面与参考一致 |
| widgets IME | 编辑框同时更新保留文字和 revision。键盘使用状态 revision。标题只读模式和确认次数 | a→b 时屏幕和保留文字都更改，键盘 painter 调用 0 次。拼音、候选、T9、数字和英文工作流共 60 次按下/抬起，最终提交“你好我是设备温度25C” |
| widgets Catalog | 同一数值供编辑页的滑块和另一页的仪表使用。页签改变可见控件，保存会挂载对话框或提示，选项变化会切换按钮整套样式 | 两次拖动采样均复用原树。切换到仪表页时旧滑块卸载，新仪表显示刚修改的数值 |
| Alarms preview | 直接使用产品的 AlarmApp 和容量规划。回放按公共宿主接口验证业务应用 | 产品的 16 条触摸记录全部通过完整参考画面对照 |
| Alarms diagnostics | Redraw 主动改变根 revision，重现发送了像素却没有可见变化的问题。Overflow 请求 64 行，超过 8 行的静态上限 | 报告记录重绘、0 像素差异与实际发送。ItemLimit 对应页面 7 和 Key(100)，失败后仍显示上一个已提交帧 |
| Web editor 与 owner | 编辑状态用根背景颜色显示，子控件可继承根颜色。相同颜色和仅预约切换的操作都跳过提交。页面、控件种类、编辑器身份与模态根的替换走结构更新 | 三个独立 Wasm 产品各自规划容量。真实 Chromium 中 30 帧 Canvas 与桌面像素完全相同，并检查异步 IME、指针和失效 owner |
| device-ui 模板 | 普通字段 setter 更新亮度。一个状态写入驱动滑块和百分比。主题影响整套样式，参与结构投影 | 用 SDK 自己的字体和正式容量运行拖动。两次 move 都复用当前树，两个输出值及完整像素一致。另有 headless 和 ARM release 交叉编译 |

## 同一可变对象的多个读者

IME 的键盘按下可能改变键面、已编辑内容、当前模式或确认次数。事件处理可以更新对象后返回一次 `Change::Sources(Fields::MASK)`。声明把键面与编辑文本映射到各自的视觉 revision，把模式映射到枚举值。引擎只检查这个组中已挂载的来源，用与上次提交相同的键剔除无变化读者。

```rust
output_sources! {
    struct Fields for DemoModel {
        Editor: [FixedTextEditor<128>] => editor @ FixedTextEditor::revision,
        Keyboard: [ImeState] => ime @ ImeState::revision,
        Mode: [ImeState] => ime @ |ime| ime.mode() as u8,
        Done: u16 => done_count,
    }
}
```

精确投影适用于对象自身已经维护视觉版本或枚举值的情况。同一键必须覆盖该读者全部可见依赖，包括输入法模式、遮罩或光标等。哈希碰撞或两个提交之间回绕的计数器会破坏这个契约。

同一个模型成员可以出现在多个投影里。通过其中任何一个 `Field::set` 或 `Field::edit` 修改成员，声明都会把这个成员的全部投影放进变更掩码。掩码在编译期计算。多成员事务返回 `Fields::MASK`，引擎检查组内已挂载的投影，复用已规划源的 `u64` 缓存。独立消费者分别通过两个投影的 setter 和 edit 修改同一对象。重复写入、单个投影变化、两个投影同时变化分别触发 0、1、2 个 formatter。

## 软键盘指针回放

原始轨迹在 [ime-workflow.trace](../../crates/widgets/examples/assets/ime-workflow.trace)。逐条探针数据见[迁移前](results/ime-pointer-before.csv)和[迁移后](results/ime-pointer.csv)。在 320×240 的测试配置中，键盘发出 45–81 条绘制命令，最大可记录跨度为 511。迁移前 60 次输入均改变框架的 pressed mask，首条还改变焦点，所有输入都回退。用同一业务消息绕开框架焦点变化的对照中，第一条 Down 可以原地更新。

允许带 pressed 变化的已绑定叶在验证条件下重画后，有 44/60 次复用原树，60/60 次均与完整重建逐像素一致。其余 16 次中，首次移焦占 1 次。先遇到编辑框或键盘命令限制的有 9 次。先遇到状态标签测量变化的有 6 次。96 ms 的候选变化把键盘命令从 81 条变为 75 条。一个输入可以同时影响多个控件，CSV 中的 first_rejection 记录该事务先碰到的条件。

## 独立 SDK 验收

`python3 checks/demo-migration/check-sdk.py` 使用 Cargo 的离线发布归档重建 vendor，以空 CARGO_HOME 执行模板、交叉构建和独立消费者测试。传入 `--browser` 和 Chrome/Chromium 可执行文件即可运行 Web 编辑器和跨宿主画面对照。

最终验收从 16 个归档构建。模板的拖动测试、headless 和 ARM release 编译通过。独立消费者共有 10 个测试，覆盖同一字段的多投影、组合绘制、结构回退和提交失败重试。打包后的 IME 示例逐条重放，60 个时间点的保树结果与逐帧记录一致。[归档 SHA-256](results/sdk-archives.csv) · [主机、SDK 与浏览器原始输出](results/host-sdk-validation.log)
