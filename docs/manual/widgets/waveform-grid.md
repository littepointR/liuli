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
@tab 页面 DSL
```rust
output_sources! {
    struct ScopeFields for Model {
        Mini: [SampleRing<24>] => mini_ring @ SampleRing::revision,
        Scope: [WaveformBuffer<64>] => scope @ WaveformBuffer::revision,
    }
}
const SCOPE_REV: Output = output!(
    widget(NodeKind::Custom),
    [ref wave = ScopeFields::Scope.source()],
    LeafUpdate::new().revision(wave.revision())
);

page! { page SCOPE_VIEW(Key(1)) {
    inputs: ScopeFields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 1. 原生 Sparkline：直接绑定 SampleRing 字段或自定义样本切片
        Sparkline(Key(420)) {
            size: (Fill, Px(36));
            samples: mini_ring;
        }
        // 2. 环形高速示波画布 + 局部修订号输出
        Custom(Key(421)) {
            size: (Fill, Px(110));
            fg: theme.text; accent: theme.accent;
            output: &SCOPE_REV;
        }
    }
}}

page! { interactions(m) {
    paint_only(Key(421)) => true; // 仅重绘波形矩形，跳过全页重排
    paint(Key(421), p, c) => paint_waveform(&m.scope, -100, 100, true, p, c);
}}
```
@tab 采样定时与局部重绘
```rust
// 定时器采样写入（App::on_timer + next_deadline，配合 ScopeFields::Scope.edit(...) 返回局部脏源）：
model.scope.push(latest_adc_mv);
model.scope.decay_peak(2);

// 声明纯重绘跳过布局重建：
fn animation_paints_only(k: Key) -> bool { k == Key(421) }
```
@tab 波形、电平条与热力阵
```rust
let mut ui = ThemedUi::new(root, theme);
ui.sparkline_ring(Key(420), &model.mini_ring)?;
ui.raw().custom(Key(421), NodeProps::new().size(Length::Fill(1), Length::Px(110)).fg(theme.text).accent(theme.accent))?;

fn paint_model(m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let theme = m.theme;
    match k {
        Key(421) => paint_waveform(&m.scope, -100, 100, true, props, canvas),
        Key(422) => paint_vu_meter(m.db, 100, m.peak, 10, true, props, canvas),
        Key(423) => paint_status_grid(3, 6, &m.temps, 0, 100, theme.accent, theme.danger, props, canvas),
        _ => Ok(()),
    }
}
```
:::

真实工程实例：[设置诊断实时波形](../../../apps/settings/src/pages/dashboard.rs) · [单色波形与矩阵展示](../../../apps/mono-demo/src/pages.rs) · [Sparkline 采样绑定测试](../../../checks/capacity-consumer/tests/page_dsl.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 `Sparkline` 与容量预算**：在页面中直接用 `samples: ring;` 绑定模型里的 `SampleRing<N>`（内部生成 `Output::samples_for(NodeKind::Sparkline, ...)`），或传闭包 `samples: |out| ...;`；局部样式通过 `ComponentParts::with_sparkline` 定制；节点总数和采样槽位分别受 `LIULI_MAX_SPARKLINES` 与 `LIULI_MAX_SPARKLINE_SAMPLES` 静界约束。
- **高速示波纯重绘通道**：`WaveformBuffer<N>` 每次采样推入自动递增 `revision()`；将该版本号放入 `LeafUpdate::revision` 并在 `interactions` 中配置 `paint_only(SCOPE) => true;` 后，刷新采样只执行 8 行条带重绘，零重排版耗时。
- **单色自动点纹与电芯矩阵**：`paint_vu_meter` 通过 `vertical: bool` 切换横竖排向，`paint_status_grid` 在单色屏自动切换 4 档梯度点纹与反白读数。

### 页面 DSL 语法

```rust
Sparkline(Key(420)) { size: (Fill, Px(36)); samples: mini_ring; }
Custom(Key(421)) { size: (Fill, Px(110)); fg: theme.text; accent: theme.accent; output: &SCOPE_REV; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `WaveformBuffer::<N>` | 环形采样缓冲区 | `.push` / `.decay_peak` / `.sample_at` / `.peak_hold` / `.revision()` |
| `paint_waveform` | 示波波形与峰值参考线绘制 | `(buf, min, max, show_peak_hold, props, canvas)` |
| `paint_vu_meter` | 横向或纵向分段音量电平条 | `(level, max_level, peak, segments, vertical, props, canvas)` |
| `paint_status_grid` | `rows × cols` 多通道热力矩阵 | `(rows, cols, values, min, max, low_col, high_col, props, canvas)` |
| `ThemedUi::sparkline` / `sparkline_ring` | 嵌入式极简趋势折线 | 复用核心趋势线绘制引擎 |
