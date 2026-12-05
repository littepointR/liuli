# 图片、图层与 3D 变换

:::lead
逐条带免整图解码流式位图结合按需分配的半透明毛玻璃层与 Y 轴 3D 投影，大幅节省片上内存并保持精确触摸点击。
:::

:::specs
模块: 位图与图层合成 | 特性门: 默认 L565 位图 (图层/毛玻璃可选) | 3D 旋转精度: 0..255
:::

:::playground layer-tilt-lab

## 工作原理

:::cards
@item 逐条带流式位图不占显存 | L565 流式解码
带有透明通道与行程压缩的图片直接编入只读区。画面绘制到某 8 行条带时仅就地解出相交的像素点阵，省去解压整张大图所需的大块静态缓冲。
@item 独立离屏层、模糊与 3D 投影 | 高阶合成
启用增强图层能力后，弹窗与卡片可开启背景实时盒式模糊、多级透明度淡入淡出及绕纵轴三维倾斜投影；芯片具备图形引擎时可直接挂接硬件加速。
:::

:::steps
### 1. 图片压缩与按需挂载
离线将源图转换为紧凑 16 位色加可选透明掩码的只读资源，并在声明卡片时标定是否采用独立图层或毛玻璃材质。

### 2. 缓存复用避免重复绘制
在列表平移或滚动过程中，增强光栅器自动比对图层内容变更；纯位移图层直接搬移复用现有离屏像素，避免重复栅格化耗时。

### 3. 合成变换保持命中准确
三维倾斜投影在输出合成阶段执行扫描行水平缩放映射，而底层点击触摸区域与焦点边界依然与操作逻辑紧密协同。
:::

## 典型用法

:::tabs
@tab 静态资产与旋转贴图
```rust
const TAPE_LOGO: &[u8] = include_bytes!("../assets/tape.l565");
static TAPE_BMP: Bitmap = match Bitmap::from_asset(TAPE_LOGO) {
    Some(bmp) => bmp,
    None => panic!("invalid L565 asset"),
};
// 启用 bitmap-pivot 时可绕源图任意像素轴心旋转：
// static NEEDLE: Bitmap = TAPE_BMP.around_pivot(12, 48).unwrap();

// turn: 0..=255 对应 0°..360°，alpha: 0..=15
canvas.bitmap(Rect::new(10, 10, 120, 80), &TAPE_BMP, turn, 15)?;
```
@tab 运行时透明、模糊与 Y 轴旋转
```rust
// 使用 SurfaceSpec + ThemedUi::card 自动配置玻璃材质与离屏合成：
let spec = SurfaceSpec::CARD
    .with_material(Material::glass(6, 7))
    .with_compositor(Compositor::isolated(alpha_0_to_15, Projection(turn_0_to_255)));
ui.card(K_SLEEVE, spec, |c| { ... })?;
ui.raw().animate_layer(K_SLEEVE, opacity_0_to_15, turn_0_to_255)?;

// 若需手动为普通容器附加背景模糊（不与同一键的隔离 card 重复 decorate）：
ui.raw().column(K_PANEL, Props::new().size(Length::Px(120), Length::Px(80)), |c| { ... })?;
ui.raw().decorate(
    K_PANEL,
    SurfaceStyle::FLAT.with_layer(Layer::OPAQUE.with_backdrop_radius(6)),
)?;

// 页面 DSL 等价声明（surface / layer / layer_transform / layout_motion）：
page! { children(ui) {
    Column(K_PANEL) {
        size: (Px(120), Px(80));
        surface: SurfaceStyle::FLAT.with_layer(Layer::OPAQUE.with_backdrop_radius(6));
        layer: (opacity_0_to_15, turn_0_to_255);
    }
}}
```
:::

## 配置速查

| 类型与特性 | 用途说明 | 硬件与内存说明 |
|---|---|---|
| `Bitmap::from_asset` / `BitmapView::around_pivot` / `StoredBitmap` / `L565_*` | 只读区 L565 RLE + A4 透明通道位图与 `bitmap-pivot` 偏心轴心旋转 | 无整图内存拷贝，逐条带直接合成 |
| `Compositor` / `Projection` / `animate_layer` / `animate_layer_transform` / `set_layout_motion` | 0..255 Y 轴三维倾斜、离屏合成与透明渐变（页面 DSL 中对应 `layer:` / `layer_transform:` / `layout_motion:`） | 需开启 `liuli/layers` 特性 |
| `DrawAccel` / `present_with_accel` | 对接 STM32 DMA2D / 硬件混合加速接口 | 保持默认软件 `SoftAccel` 可零适配直接运行 |
| `layer-pool` / `LayerCache::with_budget` / `MemoryPlan` | 受控固定页内存池隔离离屏层缓冲并可显式限定像素预算 | `.data` 段依然严守 `0 B` |
