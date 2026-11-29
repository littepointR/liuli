# 五分钟桌面跑通

:::lead
无需任何硬件板卡或交叉编译链，直接在电脑上实时交互预览与真机像素一致的界面效果。
:::

:::specs
环境: Rust 与 Python | 输出: 本地热预览服务与回归截图 | 一致性: 逐像素对齐真机显存
:::

## 接入步骤

:::steps
### 启动展台与热预览

运行命令启动全控件展台程序，终端将输出本地预览地址：

:::tabs
@tab 常规桌面预览
```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release
```
@tab 240×536 竖屏
```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop,enhanced --action run -- --bin liuli-widget-demo --release -- --size 240x536
```
@tab 800×480 宽屏 Studio
```powershell
python tools/build-ui.py --app apps/widget-demo/Cargo.toml --app-features desktop --action run -- --bin liuli-widget-demo --release -- --studio --size 800x480
```
@tab Web 浏览器宿主
```rust
// 应用 crate 依赖 host/web（liuli-web）：
pub fn create(storage: &mut Storage, screen: Rect) -> Result<Engine<'_, 'static, MyApp>, BuildError> {
    Engine::new_in_place(storage, MyModel::default(), my_fonts(), screen, InstantMs(0))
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

每个应用只需定义状态与消息类型，并实现状态更新、声明视图和动作响应。值未变化时返回未改变标记可跳过无意义重绘，触屏滑块与编码器增量共用同一响应入口：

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
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::all(12)).gap(8).bg(Theme::DARK.background),
            move |root| {
                let mut ui = ThemedUi::new(root, Theme::DARK);
                ui.title(Key(2), TextRef::Static("亮度设置"))?;
                ui.slider(K_SLIDER, val)?;
                ui.toggle_row(Key(20), K_TOGGLE, TextRef::Static("自动调节"), auto)?;
                ui.button(K_RESET, TextRef::Static("重置"), IconKind::Reset, ButtonVariant::Secondary)
            },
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

### 运行无头回归测试

通过内置无头仿真器在主机侧离线回归全部控件树、焦点顺序与像素出力：

```powershell
python tools/check-ui.py --screenshots target/ui-shots
```
:::
