# 五分钟桌面跑通

:::lead
无需任何硬件板卡或交叉编译链，直接在电脑上实时交互预览与真机像素一致的界面效果。
:::

:::specs
环境: Rust 与 Python 3.11 或更新版本 | 输出: 原生桌面模拟窗口、网页热预览与回归截图 | 一致性: 逐像素对齐真机显存
:::

## 接入步骤

:::steps
### 启动原生窗口与热预览

命令从解压后的 SDK 根目录或源码仓库根目录运行。SDK 已附带 `tools/bin/liuli-widget-demo`（Windows 使用 `.exe`），可直接启动彩屏预览。

运行命令将直接弹出零外部依赖的原生桌面模拟窗口（Windows / Linux / macOS 全平台支持 HiDPI/Retina 像素对齐、系统原生输入法预编辑与剪贴板粘贴；若系统无图形显示会话则自动回退到本地热预览网页服务）。支持 `--filter` 切换 `rgb`/`oled`/`oled-cyan`/`oled-amber`/`lcd`/`eink` 光学滤镜、`--scale` 指定整数倍率、`--web` 显式启动网页预览；窗口内可用方向键 / `Space` / 鼠标 / 滚轮操作，文本框聚焦时支持 `Ctrl+V` / `Cmd+V` 粘贴，`F1` 显隐状态栏、`F2` 轮换屏幕滤镜、`F3` 切换脏矩形与传输条带叠加、`F4` 焦点悬停框、`F5` 暂停时钟、`F6` 或 HUD `[Key]` 模拟单键按压内缩与短中长按、`F8` 导出 `.trace` 回放轨迹、`F9` 暂停单步、`F10` 倍速时钟、`F12` 截屏：

:::tabs
@tab 常规桌面预览
在 SDK 根目录运行。

```powershell
python tools/build-ui.py --offline --app liuli-widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release
```

在源码仓库根目录运行。

```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release
```
@tab 单色 OLED 桌面窗口
SDK 和源码仓库使用同一条命令。

```powershell
python tools/build-ui.py --app apps/mono-demo/Cargo.toml --action run --app-features desktop -- --release --bin liuli-mono-demo -- --filter oled-cyan
```
@tab 240×536 竖屏
在 SDK 根目录运行。

```powershell
python tools/build-ui.py --offline --app liuli-widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --size 240x536
```

在源码仓库根目录运行。

```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --size 240x536
```
@tab 800×480 宽屏 Studio / 网页回退
在 SDK 根目录运行。

```powershell
python tools/build-ui.py --offline --app liuli-widget-demo/Cargo.toml --app-features desktop --action run -- --bin liuli-widget-demo --release -- --studio --size 800x480 --web
```

在源码仓库根目录运行。

```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop --action run -- --bin liuli-widget-demo --release -- --studio --size 800x480 --web
```
@tab Web 浏览器宿主
将 SDK 的 `tools/liuli-web.mjs` 或源码仓库的 `host/web/canvas.mjs` 复制到网页目录，命名为 `liuli-web.mjs`，与构建出的 `app.wasm` 一起提供给页面。

```rust
// 应用 crate 依赖 host/web（liuli-web）：
pub fn create(storage: &mut Storage, screen: Rect) -> Result<Engine<'_, 'static, MyApp>, BuildError> {
    Engine::new_in_place_with_fonts(storage, MyModel::default(), my_fonts(), screen, InstantMs(0))
}
liuli_web::export_app!(create);
```
```html
<canvas width="320" height="200"></canvas>
<script type="module">
  import { mount } from "./liuli-web.mjs";
  await mount(document.querySelector("canvas"), "./app.wasm");
</script>
```
:::

### 编写应用视图与状态循环

每个应用只需定义状态与消息类型，并实现状态更新、声明视图和动作响应。值未变化时返回未改变标记可跳过无意义重绘，触屏滑块与编码器增量共用同一响应入口；完整语法见 [页面 DSL 与数据绑定](../features/page-dsl.md)：

:::tabs
@tab 页面 DSL (推荐)
```rust
use liuli::prelude::*;
use liuli_widgets::Theme;

#[derive(Default)]
pub struct MyModel { pub brightness: i16, pub light: bool }

#[derive(Copy, Clone)]
pub enum MyMsg { Set(i16), Theme }

output_sources! {
    struct Input for MyModel {
        Brightness: i16 => brightness,
        Light: bool => light,
    }
}

const K_ROOT: Key = Key(1);
const K_THEME: Key = Key(2);
const K_READOUT: Key = Key(4);
const K_SLIDER: Key = Key(10);

page! {
    page CONTROLS(K_ROOT) {
        inputs: Input;
        theme: if light { Theme::LIGHT } else { Theme::DARK };

        Column {
            width: Fill; height: Fill; align: Center;
            Button(K_THEME) {
                text: "切换主题"; variant: Primary;
                activated => MyMsg::Theme;
            }
            Label(K_READOUT) { text: "{brightness:>3}%"; max_lines: 1; }
            Slider(K_SLIDER) {
                range: 0..=100; value: brightness;
                changed(v) => MyMsg::Set(v);
            }
        }
    }
}

pub struct MyApp;
impl App for MyApp {
    type Model = MyModel;
    type Msg = MyMsg;
    CONTROLS!();

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            MyMsg::Theme => Input::Light.set(m, !m.light),
            MyMsg::Set(v) => Input::Brightness.set(m, v.clamp(0, 100)),
        }
    }
}
```
@tab Rust 构建器
```rust
use liuli::prelude::*;
use liuli_widgets::{ButtonVariant, Theme, ThemedUi};

#[derive(Default)]
pub struct MyModel { pub brightness: i16, pub auto: bool }

#[derive(Copy, Clone)]
pub enum MyMsg { Set(i16), Toggle, Reset }

const K_ROOT: Key = Key(1);
const K_SLIDER: Key = Key(10);
const K_TOGGLE: Key = Key(11);
const K_RESET: Key = Key(12);

pub struct MyApp;
impl App for MyApp {
    type Model = MyModel;
    type ViewState = ();
    type Msg = MyMsg;

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            MyMsg::Set(v) if m.brightness != v.clamp(0, 100) => {
                m.brightness = v.clamp(0, 100);
                Change::View
            }
            MyMsg::Toggle => { m.auto = !m.auto; Change::View }
            MyMsg::Reset => { m.brightness = 50; m.auto = true; Change::View }
            _ => Change::Unchanged,
        }
    }

    fn view(m: &Self::Model) -> impl liuli::scene::Scene {
        let (val, auto) = (m.brightness, m.auto);
        liuli::scene::layout(
            K_ROOT,
            Props::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::all(12)).bg(Theme::DARK.background),
            move |root| root.column(Key(3), Props::new().gap(8), |column| {
                let mut ui = ThemedUi::new(column, Theme::DARK);
                ui.title(Key(2), TextRef::Static("亮度设置"))?;
                ui.slider(K_SLIDER, val)?;
                ui.toggle_row(Key(20), Key(200), K_TOGGLE, TextRef::Static("自动调节"), auto)?;
                ui.button(K_RESET, TextRef::Static("重置"), IconKind::Reset, ButtonVariant::Secondary)
            }),
        )
    }

    fn on_action(m: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
        match (ev.key, ev.kind) {
            (K_SLIDER, ActionKind::SetValue(v)) => Some(MyMsg::Set(v)),
            (K_SLIDER, ActionKind::Adjust(step)) => Some(MyMsg::Set(m.brightness + step * 5)),
            (K_TOGGLE, ActionKind::Activate | ActionKind::Toggle) => Some(MyMsg::Toggle),
            (K_RESET, ActionKind::Activate) => Some(MyMsg::Reset),
            _ => None,
        }
    }
}
```
:::

### 运行无头回归测试

通过内置无头仿真器在主机侧离线回归全部控件树、焦点顺序与像素出力：

```powershell
python tools/check-ui.py --screenshots target/ui-shots
```
:::
