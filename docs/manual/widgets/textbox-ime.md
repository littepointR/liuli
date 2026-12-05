# 文本框与中文输入法

:::lead
包含定长单行、多行文本区与全离线软键盘，内建中文拼音、九宫格、英文、数字及符号面板。
:::

:::specs
分类: 文本输入 | 节点: 每控件 1 | 状态: 容量加 48 字节 (零堆) | 单色: 清晰线框与反白键值
:::

:::playground wg-textbox-ime

## 视觉表现

:::cards
@item 拼音组词与掩码跟滚 | 文本框形态
单行框同时展示已上屏字符、带底线的组词音节串及两像素光标；密码模式隐去明文却依然保留点按定位，多行编辑支持仅点亮活动框。
@item 按需裁剪中文词库 | 体积控制
全拼音与九宫格常用汉字词库置于只读段并完全按需链接：纯英文或数值终端不引入即零增量，亦可自定义字典接口挂载专业词汇表。
:::

## 交互方式

:::cards
@item 真实字宽点击定位 | 触摸交互
触控输入框时结合当前字库度量精准跳位至最近字符边界，触控软键盘实时驱动模式切换、候选翻页与确认上屏。
@item 宿主直输与局部退格 | 键盘旋钮
接入宿主字符流通道后可直接使用实体或桌面键盘打字；微屏推荐切换九宫格按键放大指尖热区，配合返回拦截优先删字后退页。
:::

使用系统输入法组字时，切页、打开模态框或转移焦点都可能更换正在编辑的输入框。切换后，确认上一框的候选词不会写入新框；在新框内可以直接开始下一次输入。

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

`MultiLineEditor` 使用 `height: 0` 时，默认的 `widget-behaviors` 按字体和行数测量高度。关闭此特性时可显式传入像素高度，或通过应用的 `measure_custom` 提供尺寸。

:::tabs
@tab 页面 DSL
```rust
// 使用 FixedTextEditor::revision 与 ImeState::revision 做精确局部绑定
output_sources! {
    struct Fields for DemoModel {
        Editor: [FixedTextEditor<128>] => editor @ FixedTextEditor::revision,
        Keyboard: [ImeState] => ime @ ImeState::revision,
        Editing: bool => editing,
    }
}
const EDITOR: Output = output!(
    widget(NodeKind::Custom),
    [ref edit = Fields::Editor.source()],
    LeafUpdate::new().revision(edit.revision()).text(format_args!("{}", edit.display_or("输入 Wi-Fi 名称")))
);
const KEYBOARD: Output = output!(
    widget(NodeKind::Custom),
    [ref keys = Fields::Keyboard.source()],
    LeafUpdate::new().revision(keys.revision())
);

page! { page WIFI_AUTH(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        TextBoxWithFocus(Key(310)) {
            editor: &model.ssid; placeholder: "输入 Wi-Fi 名称"; active: model.editing;
            output: &EDITOR;
        }
        SoftKeyboardMeasured(Key(320)) {
            state: &model.ime; max_height: 146; fonts: model.fonts();
            output: &KEYBOARD;
        }
        MultiLineEditor(Key(330)) {
            width: Fill; height: 88; state: &model.notes;
        }
    }
}}

// interactions 中的 text 规则会自动用同一键与 if 守卫生成 App::accepts_text
page! { interactions(m) {
    text(Key(310), input, _) if m.editing => Some(Fields::Editor.edit(m, |e| e.apply(input)));
    text_target(Key(320)) => Key(310);
    pointer(Key(310), ev) => Some(Msg::TextBoxPointer(ev));
    pointer(Key(320), ev) => Some(Msg::KeyboardPointer(ev));
    paint(Key(310), p, c) => paint_text_box(&m.ssid, p, c.state, c);
    paint(Key(320), p, c) => paint_soft_keyboard(&m.ime, &DEFAULT_PINYIN_DICT, p, c);
    paint(Key(330), p, c) => paint_multi_line_editor(&m.notes, p, c.state, c);
}}
```
@tab Rust 构建器与节点式键盘
```rust
// 1. 直接函数构建单节点软键盘 / 文本框 / 多行编辑器
text_box_with_focus(ui.raw(), Key(310), &m.ssid, "输入 Wi-Fi 名称", m.focus_ssid, theme)?;
soft_keyboard(ui.raw(), Key(320), &m.ime, 136, theme)?;
multi_line_editor(ui.raw(), Key(330), Length::Fill(1), 88, &m.notes, theme)?;

// 2. 或使用原生子节点树软键盘（按键占用 base_key.sub(16 + i)，由引擎原生处理焦点环与触摸捕获）
soft_keyboard_nodes(ui.raw(), Key(400), &m.ime, &DEFAULT_PINYIN_DICT, 146, theme)?;
if let Some(ime_ev) = soft_keyboard_nodes_on_action(&mut m.ime, &DEFAULT_PINYIN_DICT, Key(400), action) {
    let _ = m.ssid.apply_ime(ime_ev);
}
```
@tab 绘制与指针桥接
```rust
// 软键盘触摸桥接 + 文本框字体测量光标点击定位：
match soft_keyboard_on_pointer(&mut model.ime, &DEFAULT_PINYIN_DICT, ev) {
    ImeEvent::None => {}
    ImeEvent::Done => { /* 完成关闭 */ }
    other => { let _ = model.ssid.apply_ime(other); }
}
text_box_on_pointer_measured(&mut model.ssid, ev, model.fonts(), FontId::Body16);

// 复杂/双向多行输入框（complex-text）：
let _ = field.place_caret_from_pointer(ev, 0);
```
:::

真实工程实例：[离线中文 IME 与局部更新 Demo](../../../crates/widgets/examples/ime_demo.rs) · [Widget Demo 输入页](../../../apps/widget-demo/src/showcase/inputs.rs) · [单色软键盘与多行编辑器](../../../apps/mono-demo/src/pages.rs)

运行输入法示例的原始指针回放：`cargo test -p liuli-widgets --features output-routing --example ime_demo`。

## 接口速查

### 特殊属性与语义约束

- **焦点归属与预编辑防泄漏**：`Engine::text_owner()` 返回当前激活框的 `TextOwner` 身份（重新挂载的新框或模态层即使复用同一 `Key` 也有新代际标识）；当焦点落在软键盘时可用 `interactions { text_target(KBD_KEY) => INPUT_KEY; }`（`App::text_target_for_focus`）维持原框输入法归属，并在 `focus_lost`（`App::on_focus_lost`）及时提交/清除未决预编辑。
- **单行与多行测量一致性**：`FixedTextEditor<CAP>` 与 `MultiLineState<CAP>` 共同接入引擎 `TextMeasurer::{caret_x, hit_byte_index}` 接口，确保长字符串横滚、`text_box_on_pointer_measured` 点击落标与真实字宽严格对齐；密码模式通过 `with_password(true)` 与 `with_password_preedit(PasswordPreedit::{Visible, Masked})` 控制组字回显策略。
- **两类软键盘与字典裁剪**：`soft_keyboard` / `soft_keyboard_measured`（单节点自绘，通过 `SoftKeyboardParts` 无截断排布按键，可用 `with_labels(SoftKeyLabels)` 本地化功能键，空间小于 `soft_keyboard_min_height(fonts)` 时自动分页）；`soft_keyboard_nodes` 直接挂载原生 `Row` + `Button` 子节点（按键占用 `base_key.sub(16 + i)`，由 `soft_keyboard_nodes_on_action` 解码）。默认 `AsciiImeDict` 不引入汉字词表；引用 `DEFAULT_PINYIN_DICT` 或 `ime-zh-font` (`ZH_BODY16`, 204 KiB `.rodata`) 时才参与链接。

### 页面 DSL 语法

```rust
TextBox(K) { editor: &m.ed; placeholder: "提示"; }
TextBoxWithFocus(K) { editor: &m.ed; placeholder: "提示"; active: m.focused; }
MultiLineEditor(K) { width: Fill; height: 88; state: &m.notes; }
SoftKeyboard(K_KBD) { state: &m.ime; height: 136; }
SoftKeyboardMeasured(K_KBD) { state: &m.ime; max_height: 146; fonts: m.fonts(); }
SoftKeyboardNodes { base_key: K_KBD; state: &m.ime; dict: &DEFAULT_PINYIN_DICT; height: 146; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `Engine::text_owner()` / `TextOwner` | 给异步宿主识别输入框 | 组字开始时保存完整返回值，后续更新、确认与取消只交给同一接收者。重新挂载的输入框或模态根即使复用原键，也有新的身份。 |
| `App::on_focus_lost` / `App::text_target_for_focus` | 焦点移出清理与软键盘焦点归属映射 | 软键盘持焦点时可将输入法归属保持在原文本框，失焦时清理临时编辑状态 |
| `liuli_widgets::ime::ZH_BODY16` (`ime-zh-font`) | 内置 16 px 常用简体中文输入法字库回退面 | 204 KiB 只读 LF4 子集，配合 `FontSet::with_fallback` 在主字体缺字时显示中文 |
| `FixedTextEditor` / `MultiLineState` | 定长单行与多行栈缓冲编辑器 | `apply_ime` / `apply_nav` / `on_pointer_measured` / `preedit_range` / `with_password` / `with_font` / `with_rtl` |
| `PasswordPreedit` | 控制密码框组字时的显示方式 | `Visible` 显示未提交文本，`Masked` 对组字也使用掩码 |
| `ImeController` / `ImeState` / `InputMode` / `ImeEvent` / `SoftKeyLabels` | 输入控制器、软键盘状态与可定制功能键标签 | 模式：`ZhPinyin`/`ZhT9`/`EnLower`/`EnUpper`/`Numeric`/`Symbols`；`ImeController` 同步取消 preedit |
| `StaticPinyinDict` / `DEFAULT_PINYIN_DICT` / `AsciiImeDict` / `ImeDict` | 内置静态词典与定制词表特性 | 不引用即零 `.rodata` 占用 |
| `text_box` / `text_box_with_focus` / `text_box_on_pointer` / `text_box_on_pointer_measured` / `paint_text_box` | 单行焦点框、真实点击定位与绘制 | 点击定位支持字体或 `TextMeasurer` 对齐中英混排 |
| `soft_keyboard` / `soft_keyboard_on_pointer` / `soft_keyboard_on_nav` / `soft_keyboard_on_action` / `paint_soft_keyboard` / `SoftKeyboardParts` | 单节点软键盘布局、按键部件几何、触摸/二维方向导航/编码器旋钮分发与绘制 | `App::accepts_text` / `App::update_text` / `App::local_back` 协同 |
| `soft_keyboard_nodes` / `soft_keyboard_nodes_on_action` | 原生 `Row` + `Button` 子节点树软键盘与子按键动作解码 | 由引擎原生处理布局、焦点环、触摸捕获、键盘与编码器导航；按键占用 `base_key.sub(16 + i)` |
| `soft_keyboard_min_height` / `soft_keyboard_measured` | 用实际 `Small12` 字体计算完整键盘高度，并按可用高度布局 | 空间不足时键盘分页，触摸、按键和旋钮都可翻页 |
| `multi_line_editor` / `paint_multi_line_editor` | 多行编辑声明与绘制 | `(ui, key, width, height, state, theme)` |

![多语种混排与光标编辑实拍](../../hardware/widget-text.png)
