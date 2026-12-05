# 字体、塑形与多语言

:::lead
免解压 4-bit 抗锯齿位图引擎搭配分页外部闪存缓存与编译期多语言表，兼顾清晰文字与复杂阿拉伯、天城文混排。
:::

:::specs
模块: 文本引擎与 i18n | 特性门: 默认静态字库 (复杂脚本可选) | 精简字库: ~27 KiB
:::

:::playground font-cache-lab

## 工作原理

:::cards
@item 片内直读与外置分页缓存 | 双重存储
常用界面字体以紧凑二进制直接驻留片内只读区零内存开销渲染；遇到上万汉字库等超大字集时，通过页缓存从外部闪存按需换入，实测滚动重复读取归零。
@item 零堆国际化与双向塑形 | 全球适配
所有产品文案在编译前即被压入静态只读数组按语种与复数规则检索；面对中东右向文字或南亚连字时按需介入矢量重排，未开启时不产生代码体积。
:::

:::steps
### 1. 静态工具预设文字与切片
构建前用字体工具抽取出界面所需字形与字偶距生成紧致字包，或把多国语言表直接编译为静态切片文件。

### 2. 布局测量与折行省略
核心引擎依据字宽表计算换行断点、最大行数与行末省略号，测量结果随节点保留而不反复回查原表。

### 3. 逐条带伽马抗锯齿合成
栅格化期间仅按当前 8 像素水平条带交叠范围抽取字形覆盖率位，结合视觉感知伽马校正合成清晰顺滑字体边缘。
:::

## 典型用法

:::tabs
@tab 静态多语言模板格式化
```rust
use liuli::core::i18n::{LocaleTable, TemplateDisplay, plural_cjk, plural_en};

let raw = LocaleTable::resolve(&LOCALES, locale_id, keys::ALARM_COUNT);
let msg_ref = ui.text_fmt(format_args!("{}", TemplateDisplay::new(raw, &[&count])))?;
```
@tab 复杂脚本与双向文字框
```rust
// 需启用 Cargo 特性: liuli = { features = ["complex-text", "text-field"] }
let mut field = TextField::new(
    text,
    fonts,
    FieldStyle { width: 240, height: 48, px: 18, foreground: fg },
    128,
)?;
field.sync_layout(size);
let _ = field.place_caret_from_pointer(ev, 0);
```
@tab 溢出省略与自适应字号
```rust
// Rust 构建器：
let props = NodeProps::new()
    .width(Length::Fill(1))
    .height(Length::Px(22))
    .max_lines(1)
    .ellipsis(EllipsisMode::Middle)
    .wrap(WrapMode::Word)
    .fit_font(true);

// 页面 DSL 等价写法（同时支持 "{field:>3}" 局部文本插值、font、line_spacing 与 letter_spacing）：
Label {
    width: Fill; height: Px(22); max_lines: 1;
    ellipsis: EllipsisMode::Middle; wrap: WrapMode::Word; fit_font: true;
    text: "读数 {value:>3}";
}
```
:::

## 配置速查

| 接口与参数 | 说明 | 默认边界 |
|---|---|---|
| `FontSet` / `Lf4Font` / `TextMeasurer` | 驻留片内 Flash 的 1/2/4-bit 字形表集合与统一文本测量（含 `caret_x` 与 `hit_byte_index`） | 默认 `4` 槽位（`LIULI_FONT_SLOTS` 可调） |
| `EllipsisMode` / `WrapMode` / `fit_font` | 省略位置、折行模式与单行降字号适配 | 支持首/中/尾省略、`WrapMode::None`、缺 `…` 时退化 `"..."` |
| `BlockCache` / `StreamingFont` / `ReadAt` | 外部 SPI Flash / SD 卡分页流式字体读取 | 建议配 `8 × 512 B` 缓存块消除重复 IO |
| `LocaleTable` / `TextKey` / `LocaleId` | 静态零堆多语言表与模板插槽 | 规范详情见 [LF4 字库格式](../../font-format.md) |
| `TextField` / `ShapingFont` / `ShapedFontSet` / `shape_paragraph_wrapped` | 阿拉伯文连字、BiDi 与天城文多行塑形（`TextField::{sync_layout, place_caret_from_pointer, on_pointer}`，`shaped-inline` 可在内联文本中启用塑形） | 仅在启用 `complex-text` / `shaped-inline` 时参与链接 |
| `liuli_widgets::ime::ZH_BODY16` (`ime-zh-font`) | 内置 16 px 常用简体中文字库回退面，配合 `FontSet::with_fallback` 接入 | 204 KiB 只读子集，需启用 `liuli-widgets/ime-zh-font` |
