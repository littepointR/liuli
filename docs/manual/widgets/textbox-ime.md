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

:::tabs
@tab 声明挂载
```rust
// Model: ssid: FixedTextEditor<64>, ime: ImeState::new(InputMode::ZhPinyin), notes: MultiLineState<128>
text_box_with_focus(ui.raw(), Key(310), &m.ssid, "输入 Wi-Fi 名称", m.focus_ssid, theme)?;
soft_keyboard(ui.raw(), Key(320), &m.ime, 136, theme)?;
multi_line_editor(ui.raw(), Key(330), Length::Fill(1), 88, &m.notes, theme)?;
```
@tab 事件响应
```rust
fn accepts_text(_: &Model, k: Key) -> bool { k == Key(310) }
fn update_text(m: &mut Model, k: Key, input: TextInput<'_>, _: InstantMs) -> Option<Change> {
    if k == Key(310) && m.ssid.apply(input) { return Some(Change::View); }
    None
}
// 软键盘触摸桥接：
match soft_keyboard_on_pointer(&mut model.ime, &DEFAULT_PINYIN_DICT, ev) {
    ImeEvent::None => {}
    ImeEvent::Done => { /* 完成关闭 */ }
    other => { let _ = model.ssid.apply_ime(other); }
}
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let ps = canvas.state;
    match k {
        Key(310) => paint_text_box(&m.ssid, props, ps, canvas),
        Key(320) => paint_soft_keyboard(&m.ime, &DEFAULT_PINYIN_DICT, props, canvas),
        Key(330) => paint_multi_line_editor(&m.notes, props, ps, canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `Engine::text_owner()` / `TextOwner` | 给异步宿主识别输入框 | 组字开始时保存完整返回值，后续更新、确认与取消只交给同一接收者。重新挂载的输入框或模态根即使复用原键，也有新的身份。 |
| `App::on_focus_lost` / `App::text_target_for_focus` | 焦点移出清理与软键盘焦点归属映射 | 软键盘持焦点时可将输入法归属保持在原文本框，失焦时清理临时编辑状态 |
| `liuli_widgets::ime::ZH_BODY16` (`ime-zh-font`) | 内置 16 px 常用简体中文输入法字库回退面 | 204 KiB 只读 LF4 子集，配合 `FontSet::with_fallback` 在主字体缺字时显示中文 |
| `FixedTextEditor` / `MultiLineState` | 定长单行与多行栈缓冲编辑器 | `apply_ime` / `apply_nav` / `on_pointer_measured` / `preedit_range` / `with_password` |
| `PasswordPreedit` | 控制密码框组字时的显示方式 | `Visible` 显示未提交文本，`Masked` 对组字也使用掩码 |
| `ImeController` / `ImeState` / `InputMode` / `ImeEvent` / `SoftKeyLabels` | 输入控制器、软键盘状态与可定制功能键标签 | 模式：`ZhPinyin`/`ZhT9`/`EnLower`/`EnUpper`/`Numeric`/`Symbols`；`ImeController` 同步取消 preedit |
| `StaticPinyinDict` / `DEFAULT_PINYIN_DICT` / `ImeDict` | 内置静态词典与定制词表特性 | 不引用即零 `.rodata` 占用 |
| `text_box_with_focus` / `text_box_on_pointer` / `text_box_on_pointer_measured` / `paint_text_box` | 单行焦点框、真实点击定位与绘制 | 点击定位支持字体或 `TextMeasurer` 对齐中英混排 |
| `soft_keyboard` / `soft_keyboard_on_pointer` / `soft_keyboard_on_nav` / `soft_keyboard_on_action` / `paint_soft_keyboard` / `SoftKeyboardParts` | 单节点软键盘布局、按键部件几何、触摸/二维方向导航/编码器旋钮分发与绘制 | `App::accepts_text` / `App::update_text` / `App::local_back` 协同 |
| `soft_keyboard_nodes` / `soft_keyboard_nodes_on_action` | 原生 `Row` + `Button` 子节点树软键盘与子按键动作解码 | 由引擎原生处理布局、焦点环、触摸捕获、键盘与编码器导航；按键占用 `base_key.sub(16 + i)` |
| `soft_keyboard_min_height` / `soft_keyboard_measured` | 用实际 `Small12` 字体计算完整键盘高度，并按可用高度布局 | 空间不足时键盘分页，触摸、按键和旋钮都可翻页 |
| `multi_line_editor` / `paint_multi_line_editor` | 多行编辑声明与绘制 | `(ui, key, width, height, state, theme)` |

![多语种混排与光标编辑实拍](../../hardware/widget-text.png)
