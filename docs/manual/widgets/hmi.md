# 工业表单与向导横幅

:::lead
集成参数设置行、折叠面板、缩进树、步进向导、警示横幅、缺省空页与底部物理功能键栏。
:::

:::specs
分类: 工业人机 | 节点: 每元件 1 至 4 | 状态: 布尔展开位 (零堆) | 单色: 斜纹边带配两像素粗框
:::

:::playground wg-hmi

## 视觉表现

:::cards
@item 参数行、折叠栏与缩进树 | 表单与树
参数设置行提供图标、副标题、报错红标及窄屏上下紧凑布局；折叠首行自动翻转展开箭头；树节点自动画出父子层次缩进线。
@item 向导、横幅与物理硬键栏 | 状态引导
步骤向导窄屏时自动隐藏文字只留序号圆圈；警告横幅在黑白屏切换斜纹警示条配两像素边框；功能键栏直连工业按键对应位。
:::

## 交互方式

:::cards
@item 整行响应与子按键索引 | 点击映射
折叠头、树节点行与警告横幅按键内置点击能力，触发基准键或固定偏移按钮键；底排功能栏依序把按下传给前四路功能标识。
@item 无色彩失真报错提示 | 聚焦与告警
携带错误信息字段的设置行会在边界同步画出显著轮廓提示，在单色屏幕同样保有完整无遗漏的校验感知。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
form_row(ui.raw(), 600, FormRowSpec::new(TextRef::Static("过流保护")).with_icon(IconKind::Warning).with_error(TextRef::Static("超上限")), theme, |tr| {
    ThemedUi::new(tr, theme).toggle(Key(608), model.ocp)
})?;
accordion_header(ui.raw(), Key(610), TextRef::Static("串口通道"), Some(TextRef::Static("4 已开启")), model.exp, theme)?;
tree_row(ui.raw(), Key(615), TreeNodeSpec::new(TextRef::Static("Bus0"), 0).with_children(true, model.exp), theme)?;
wizard_steps(ui.raw(), Key(620), &["配网", "校验", "完成"], model.step, 36, theme)?;
banner(ui.raw(), 630, BannerKind::Warning, TextRef::Static("未检出 SD 卡"), Some(TextRef::Static("重试")), theme)?;
empty_state(ui.raw(), 650, IconKind::Search, TextRef::Static("暂无记录"), TextRef::Static("请先采集数据"), None, theme)?;
softkey_bar(ui.raw(), 670, &["返回", "校准", "保存", "帮助"], Some(1), theme)?;
```
@tab 事件响应
```rust
fn on_action(_m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (Key(610), ActionKind::Activate) => Some(Msg::ToggleAccordion),
        (Key(615), ActionKind::Activate) => Some(Msg::ToggleTreeNode),
        (Key(633), ActionKind::Activate) => Some(Msg::RetryMountSd), // banner action = base + 3
        (Key(672), ActionKind::Activate) => Some(Msg::Calibrate),    // softkey[1] = base + 2
        _ => None,
    }
}
```
@tab 绘制回调（关闭 widget-behaviors 时）
```rust
// 默认开启 widget-behaviors 时 tree_row 与 wizard_steps 已自完备绘制；
// 若关闭默认特性，或在额外警示条纹键上自定义绘制，可在 paint_model 中处理：
fn paint_model(m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let mono = canvas.is_monochrome();
    let ps = canvas.state;
    match k {
        Key(615) => paint_tree_row(TreeNodeSpec::new(TextRef::Static("Bus0"), 0), props, ps, canvas),
        Key(620) => paint_wizard_steps(&["配网", "校验", "完成"], m.step, 0, props, canvas),
        Key(631) => paint_banner_accent_stripe(Rect::from_point_size(Point::zero(), canvas.size()), mono, BannerKind::Danger.accent_color(m.theme), canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `form_row` / `FormRowSpec` | 表单参数与开关合成行 | 从 `base_key` 起占用 8 个槽位（`value_text` 位于 `base_key + 7`），相邻行间隔至少 `+10` |
| `accordion_header` / `tree_row` / `TreeNodeSpec` / `paint_tree_row` | 折叠头与多级缩进树 | 默认 `widget-behaviors` 自动绘制；关闭默认特性时在 `paint_model` 调用 `paint_tree_row` |
| `wizard_steps` / `WizardStepParts` / `paint_wizard_steps` / `wizard_steps_on_action` | 进度步骤引导条、共享分段几何与多模态动作解码 | 支持 `SetValue` / `Adjust` / `Activate`；`< 160 px` 时自动精简只显编号圆圈 |
| `wizard_steps_row` / `wizard_steps_row_action` | 原生 `Row` + `Button` 子节点多步骤条与点击步骤索引解码 | 无 128 字节缓存截断与 6 步上限，完整承载长 CJK 标签与任意步骤数 |
| `banner` / `BannerKind` / `banner_action_triggered` / `paint_banner_accent_stripe` | 分级提醒横幅及动作解码 | `Info`/`Success`/`Warning`/`Danger`；动作按钮固定占 `base_key + 3` |
| `empty_state` / `empty_state_action_triggered` / `softkey_bar` / `softkey_bar_action` | 缺省引导、硬键底栏与动作解码 | `empty_state` 按钮占 `base_key + 4`；`softkey_bar` 至多占 `base_key + 1..=4` |
