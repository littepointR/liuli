# 离线二维码

:::lead
片上实时编码版本号一至四点阵，支持亮色静区防反转与同横行黑色像素块命令合并。
:::

:::specs
分类: 浮层与标识 | 节点: 1 (自绘节点) | 状态: 148 字节 (零堆) | 单色: 亮底深黑静区配整数倍率放大
:::

:::playground wg-qrcode

## 视觉表现

:::cards
@item 纠错容量与命令合并 | 绘制优化
同时提供低档七十八字节与中档六十二字节两级纠错；光栅渲染时把同行相邻黑块并作单条矩形指令发出，大幅减少描画队列消耗。
@item 暗黑主题亮底防反色 | 扫码适配
手机扫码器极易漏识黑底亮色反相矩阵，控件在暗黑主题下自动把背景与模块颜色反转为白底黑点，确保弱光屏幕依然秒扫成功。
:::

## 交互方式

:::cards
@item 整数倍率清晰缩放 | 锐利边缘
绘制器按容器剩余尺寸求取最大整数倍率点阵放大，避免半像素模糊插值；超出七十八字节版本上限时安全返空而不越界截断。
@item 静区最小留白建议 | 工程落地
紧凑百二十八乘六十四屏幕上建议保留至少两个模块宽的纯白静区并保证总显示宽在五十像素以上，配合标签页按需切换配网与诊断码。
:::

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
output_sources! {
    struct QrFields for Model {
        QrRev: u32 => qr_rev,
    }
}
const QR_REV: Output = output!(
    widget(NodeKind::Custom),
    [rev = QrFields::QrRev.source()],
    LeafUpdate::new().revision(rev)
);
const SAMPLE_QR: Option<liuli_widgets::QrCode> = liuli_widgets::QrCode::encode_bytes(b"pair", QrEcc::Low);

page! { page PAIRING_QR(Key(1)) {
    inputs: QrFields;
    theme: Theme::DARK;
    Column {
        align: Center;
        match model.qr.as_ref() variants([None, SAMPLE_QR.as_ref()]) {
            Some(q) => {
                QrCode(Key(700)) { qr: q; side_px: 96; output: &QR_REV; }
            }
            None => {}
        }
    }
}}

page! { interactions(m) {
    paint(Key(700), props, canvas) => match &m.qr {
        Some(q) => paint_qr_code(q, 2, props, canvas),
        None => Ok(()),
    };
}}
```
@tab 更新载荷与局部重绘
```rust
// 在 Model 预先编好矩阵（仅 148 B），避免在每次 view 重复计算；
// 载荷变更后重新编码并递增版本号返回局部脏源，不重建整页：
let next = liuli_widgets::QrCode::encode_bytes(new_url.as_bytes(), QrEcc::Low);
let structure_changed = model.qr.is_some() != next.is_some();
model.qr = next;
let revision = model.qr_rev.wrapping_add(1);
let change = QrFields::QrRev.set(model, revision);
return if structure_changed { Change::View } else { change };
```
@tab Rust 构建器与绘制
```rust
let qr = QrCode::encode_bytes(b"https://liuli.dev/bind?id=A1024", QrEcc::Medium);

if let Some(ref q) = model.qr {
    qr_code(ui.raw(), Key(700), q, 96, theme)?;
}

fn paint_model(m: &Model, k: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if k == Key(700)
        && let Some(ref q) = m.qr
    {
        return paint_qr_code(q, 2, p, c);
    }
    Ok(())
}
```
:::

真实工程实例：[单色配网二维码](../../../apps/mono-demo/src/pages.rs) · [手册实验台二维码](../../../apps/manual-demo/src/lib.rs)

## 接口速查

### 特殊属性与语义约束

- **字节容量与安全溢出**：`QrCode::encode_bytes(bytes, ecc)` 在纯栈上执行版本号 `1..=4` 的 Reed-Solomon 编码（`148 B` 结构体），`QrEcc::Low` 最多容纳 `78 B`、`QrEcc::Medium` 最多 `62 B`；输入超限时安全返回 `None` 而不发生越界或静默截断。建议预先编码保存在模型中，避免每帧构建重复计算。
- **暗主题防反色与静区尺度**：`paint_qr_code(qr, quiet_modules, props, canvas)` 在暗黑主题下自动反转为亮底黑点静区（保证手机摄像头稳定识别），并按可用正方形边长 `side_px` 取最大整数倍放大（消除半像素插值模糊）；在 `128×64` 屏幕建议保持 `quiet_modules >= 2` 且 `side_px >= 50`。
- **行指令合并**：光栅化时自动把同行连续黑块合并成单条填充指令，大幅节省 `LIULI_MAX_COMMANDS`。

### 页面 DSL 语法

```rust
QrCode(Key(700)) {
    qr: q;
    side_px: 96;
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `QrEcc` | `Low` (~7% 容错, 78 B) / `Medium` (~15%, 62 B) | 按实际字符长度权衡版本尺寸 |
| `QrCode::encode_bytes` | 纯栈片上 Reed-Solomon 编码 | 返回 `Option<QrCode>`，超容安全返回 `None` |
| `qr_code` / `paint_qr_code` | 节点挂载与整数倍静区描画 | `quiet_modules >= 2` 确保暗处亮底可扫性 |
