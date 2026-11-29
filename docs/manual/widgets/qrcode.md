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
绘制器按容器剩余尺寸求取最大整数倍率点阵放大，避免半像素模糊插值；超出一百二十八字节版本上限时安全返空而不越界截断。
@item 静区最小留白建议 | 工程落地
紧凑百二十八乘六十四屏幕上建议保留至少两个模块宽的纯白静区并保证总显示宽在五十像素以上，配合标签页按需切换配网与诊断码。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
// 在 Model 预先编好矩阵（仅 148 B），避免在每次 view 重复计算：
let qr = QrCode::encode_bytes(b"https://liuli.dev/bind?id=A1024", QrEcc::Medium);

if let Some(ref q) = model.qr {
    qr_code(ui.raw(), Key(700), q, 96, theme)?;
}
```
@tab 更新内容
```rust
// 载荷变更后重新编码即自动刷新版本戳触发脏区重绘：
model.qr = QrCode::encode_bytes(new_url.as_bytes(), QrEcc::Low);
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, p: &StoredProps, _ps: PaintState, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if k == Key(700)
        && let Some(ref q) = m.qr
    {
        return paint_qr_code(q, 2, p, c);
    }
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `QrEcc` | `Low` (~7% 容错, 78 B) / `Medium` (~15%, 62 B) | 按实际字符长度权衡版本尺寸 |
| `QrCode::encode_bytes` | 纯栈片上 Reed-Solomon 编码 | 返回 `Option<QrCode>`，超容安全返回 `None` |
| `qr_code` / `paint_qr_code` | 节点挂载与整数倍静区描画 | `quiet_modules >= 2` 确保暗处亮底可扫性 |
