# 示波器与状态矩阵

:::lead
面向高速采样的零堆环形波形、分段电平条、迷你趋势线与多路电芯热力阵。
:::

:::specs
分类: 数据可视化 | 节点: 1 | 状态: 采样翻倍加 12 字节 (零堆) | 单色: 四档密度点纹配反白值
:::

:::playground wg-waveform

## 视觉表现

:::cards
@item 峰值保持与高刷示波 | 波形缓冲
环形数组持续接纳硬件采样点并维护慢速衰减峰值线，可直接在波形峰值高度渲染水平参照刻度线。
@item 音平条与四档热力阵 | 多通道矩阵
音平条兼容横竖双排向及峰值滑块；热力阵把二维电芯或温区矩阵映射为状态色块，单色屏自动退化为四档渐变斜纹网点配反白数字。
:::

## 交互方式

:::cards
@item 定时采样与一键冻结 | 数据写入
硬件采样回调周期写入最新读数即可自增版本号；可搭配控制按钮暂停推进，保持当前峰值抓拍画面便于故障诊断。
@item 跳过布局高速重绘 | 性能优化
将波形所在自定义节点声明为纯重绘模式后，每次推送采样新点直接光栅更新波形矩形，不再重算全页布局。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
// Model: scope: WaveformBuffer::<64>::new(), temps: [i16; 18]
let mut ui = ThemedUi::new(root, theme);
ui.sparkline_ring(Key(420), &model.mini_ring)?;
ui.raw().custom(Key(421), NodeProps::new().size(Length::Fill(1), Length::Px(110)).fg(theme.text).accent(theme.accent))?;
```
@tab 采样与重绘
```rust
// 定时器采样写入（App::on_timer + next_deadline）：
model.scope.push(latest_adc_mv);
model.scope.decay_peak(2);

// 声明纯重绘跳过布局重建：
fn animation_paints_only(k: Key) -> bool { k == Key(421) }
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, k: Key, props: &StoredProps, _ps: PaintState, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let mono = theme.is_monochrome();
    match k {
        Key(421) => paint_waveform(&m.scope, -100, 100, true, mono, props, canvas),
        Key(422) => paint_vu_meter(m.db, 100, m.peak, 10, true, mono, props, canvas),
        Key(423) => paint_status_grid(3, 6, &m.temps, 0, 100, mono, props, canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `WaveformBuffer::<N>` | 环形采样缓冲区 | `.push` / `.decay_peak` / `.sample_at` / `.peak_hold` |
| `paint_waveform` | 示波波形与峰值参考线绘制 | `(buf, min, max, show_peak_hold, mono, props, canvas)` |
| `paint_vu_meter` | 横向或纵向分段音量电平条 | `(level, max_level, peak, segments, vertical, mono, props, canvas)` |
| `paint_status_grid` | `rows × cols` 多通道热力矩阵 | `(rows, cols, values, min, max, mono, props, canvas)` |
| `ThemedUi::sparkline` / `sparkline_ring` | 嵌入式极简趋势折线 | 复用核心趋势线绘制引擎 |
