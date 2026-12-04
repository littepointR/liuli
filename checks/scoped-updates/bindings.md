# 控件字段绑定

LVGL Profile 在创建经验滑块时给出字段与格式。控件在自己的叶上挂载输出，构建阶段直接得到最终属性。开关行接受布尔常量或字段绑定。数值编辑器和范围滑块接受普通数值或绑定。库外控件仍可使用原有的输出声明。[应用代码](../../apps/lvgl-widgets/src/pages.rs) · [SDK 模板](../../templates/device-ui/src/lib.rs)

```rust
liuli_widgets::slider_readout(
    ui, Key(67), 0..=100, 1,
    liuli_widgets::bind!(values, ProfileInputs::Experience, "{}%"),
    m.measurer(),
)?;
```

独立消费者让即时读数和绑定读数接收相同输入。52 像素的窄容器、从右向左布局、非零初值、端点外拖动、旋钮调整及设备直接写入均覆盖。初值 36 在范围 -20 至 20 内的拇指值应为 20，格式化读数仍显示业务模型的“36 dB”。这条检查在第一版读出了未夹紧的拇指值 36。修复后初次挂载与局部更新共用范围语义。[消费者](../../crates/widgets/tests/slider_readout.rs) · [失败与通过日志](results/binding-tests.log)

另一个反例将不同页面的 i16 字段安排在同一个物理槽。当控件只携带槽号时，错误页面的字段被接受。控件现在保留完整的源地址和 Rust 类型。普通滑块、带读数滑块都在错误页挂载时报错。正确页的初值和消息更新可以提交。实际 Profile 轨迹共 9 帧，32、48、64 ms 的拖动每帧跳过整页构建和应用自绘，完整绘制命令与像素等于整页参考。[跨页消费者](../../checks/capacity-consumer/tests/widget_bindings.rs) · [LVGL 原始输入和逐帧比较](results/lvgl-bindings.csv)

运行 `python3 checks/scoped-updates/template-cost.py` 进行链接成本对照。同一份 SDK 模板分别通过字段接口和直接向叶挂载 Output 构建，容量、字体、链接脚本及驱动程序相同。两个目标均保留 2 个绑定和 1 个状态源。字段接口相对直接挂载，U545 的 Flash 占用从 198,116 增至 198,148 B，H743 从 197,716 增至 197,732 B。四份固件静态 RAM 均为 24,544 B。Flash 取 objcopy 后的加载映像长度，静态 RAM 取 .data 与 .bss 之和。这是模板的交叉链接测量。四份 ELF（本地归档 `results/template-bindings-elfs.tar.gz`，未入库） · [各配置的字节数](results/template-bindings.csv)

从冻结的工作区打包 16 个 crate，逐字节核对其中 275 份 Rust 源文件和 Cargo 原始清单。空 Cargo Home 中仅使用这些制品和离线依赖，模板预览、ARM 发布构建通过，独立消费者的 15 项引擎回归、7 项控件回归和 1 项模板回归全部通过。同一组制品的浏览器回放逐像素比对了 30 帧 Canvas 和桌面参考，并验证 UTF-8 输入、IME 焦点、指针顺序及宿主释放行为。[制品 SHA-256](results/sdk-archives.csv) · [独立消费者原始日志](results/sdk-validation.log) · [浏览器原始日志](results/sdk-browser.log)
