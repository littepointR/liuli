# 分段安全与协议输入

:::lead
面向设备安全码、网口地址与总线十六进制寄存器，免软键盘实现防呆分段录入。
:::

:::specs
分类: 数值输入 | 节点: 1 (自绘节点) | 状态: 12至20字节 (零堆) | 单色: 整段反白填充标记当前段
:::

:::playground wg-segmented

## 视觉表现

:::cards
@item 三种分段形态 | 结构定义
安全码支持四至八位数字掩码遮蔽与候选预览；地址框把四组网段限制在零至二五五防止非法数字；十六进制支持两、四、八位紧凑录入。
@item 1bpp 单色焦点区分 | 二值策略
黑白 OLED 模式下，当前编辑的网段或半字节采用整块实体反白填充配反色字符渲染，无需灰度也能一眼锁定正在调节的位置。
:::

## 交互方式

:::cards
@item 点击字段跳段 | 触摸交互
直接点按地址或十六进制串中的任意字段，光标随即跳至该段激活微调；轻触安全码框可顺序确认推进。
@item 编码器与五向键多段巡游 | 键盘旋钮
三类控件内置多段复合输入角色声明：旋钮顺逆转动调节当前分段、短按确认自动推进到下一段并在末段完成后退出编辑态；五向按键支持左右键直接切段、上下键改值。
:::

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
page! { page NETWORK(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        PinInputSized(Key(110)) {
            state: &model.pin; width: Fill; height: 28;
            output: &PIN_OUT;
        }

        Ipv4Input(Key(111)) {
            state: model.ip; width: Fill;
            output: &IPV4_OUT;
        }

        HexInput(Key(112)) {
            state: model.reg; width: Fill;
            output: &HEX_OUT;
        }
    }
}}

// impl App 内通过 interactions 接管局部退格、触摸分段跳点、动作与自绘：
page! { interactions(m) {
    back(Some(Key(110))) if !m.pin.is_empty() => Some(Msg::PinBack);
    pointer(Key(111), ev) => Some(Msg::IpPointer(ev));
    action(ev) if ev.key == Key(111) => Some(Msg::IpAction(ev));
    paint(Key(110), p, c) => paint_pin_input_with_caption(&m.pin, p, c.state, FontId::Small12, c);
    paint(Key(111), p, c) => paint_ipv4_input(m.ip, p, c.state, c);
    paint(Key(112), p, c) => paint_hex_input(m.reg, p, c.state, c);
}}
```
@tab Rust 构建器
```rust
pin_input(ui.raw(), Key(110), &model.pin, Length::Fill(1), theme)?;
ipv4_input(ui.raw(), Key(111), model.ip, Length::Fill(1), theme)?;
hex_input(ui.raw(), Key(112), model.reg, Length::Fill(1), theme)?;

fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    if ev.key == Key(111) {
        let mut ip = m.ip;
        if ip.on_action(ev) { return Some(Msg::SetIp(ip)); }
    }
    None
}
fn local_back(m: &Model, _focus: Option<Key>) -> Option<Msg> {
    (!m.pin.is_empty()).then_some(Msg::PinBack)
}
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let ps = c.state;
    match k {
        Key(110) => paint_pin_input(&m.pin, p, ps, c),
        Key(111) => paint_ipv4_input(m.ip, p, ps, c),
        Key(112) => paint_hex_input(m.reg, p, ps, c),
        _ => Ok(()),
    }
}
```
:::

真实工程实例：[单色分段输入页](../../../apps/mono-demo/src/pages.rs) · [Widget Demo 分段输入](../../../apps/widget-demo/src/showcase/inputs.rs)

## 接口速查

### 特殊属性与语义约束

- **多段复合输入角色 (`segments`)**：三类控件底层均设置多段 `InputSpec`（`segments` 分别对应 PIN 候选与格位、`Ipv4` 4 段、`Hex` 2/4/8 半字节），使旋钮确认键自动推进分段并在末段退出编辑态、五向键支持左右换段与上下改值；做字段级局部刷新时可通过 `LeafUpdate::new().revision(...).segment(...)` 只重算并高亮变更分段。
- **`PinInputState::<N>` 与窄屏字号**：泛型 `N` 控制 `4..=8` 位密码长度，构造参数决定是否掩码隐藏；`pin_input_sized` 显式指定总高度；`128 px` 窄屏建议配合 `paint_pin_input_with_caption` 传入 `FontId::Small12` 防止数字键盘标签溢出；`back(Some(KEY))` 可优先拦截返回键实现退格清空。
- **协议数值钳位**：`Ipv4InputState` 自动保证每段处于 `0..=255`；`HexInputState` 通过 `step_active_nibble(delta)` 按 `0x0..=0xF` 半字节回绕调整。

### 页面 DSL 语法

```rust
PinInput(Key(110)) { state: &model.pin; width: Fill; }
PinInputSized(Key(110)) { state: &model.pin; width: Fill; height: 28; }
Ipv4Input(Key(111)) { state: model.ip; width: Fill; }
HexInput(Key(112)) { state: model.reg; width: Fill; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `PinInputState::<N>` / `pin_input` / `pin_input_sized` / `paint_pin_input` / `paint_pin_input_with_caption` | `4..=8` 位密码与掩码录入 | `PinInputState::<6>::new(true)` 开启脱敏掩码；`pin_input_sized` 显式指定高度；`_with_caption` 指定按键区字号 |
| `Ipv4InputState` / `ipv4_input` / `paint_ipv4_input` | 四组 `0..=255` 网段录入 | 内置 `on_action` 与 `on_pointer` |
| `HexInputState` / `hex_input` / `paint_hex_input` | `2`/`4`/`8` 位十六进制调试 | 额外提供 `step_active_nibble(delta)` |
| `App::local_back` / `FontId::Small12` | 局部退格拦截与微屏小字号 | `128 px` 窄屏建议选用 `FontId::Small12` |
