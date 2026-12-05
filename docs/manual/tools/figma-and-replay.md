# 字体、Figma 与回放测试

:::lead
零外部运行依赖的离线工具箱：打包位图字库与图片、同步设计规范、运行实板轨迹像素回归。
:::

:::specs
脚本目录: tools | 外部依赖: 零网络零三方 | 字库上限: 双槽共 32 KiB
:::

## 工作流程

:::steps
### 打包校验资产与多语言字典

通过离线命令将矢量字体转为四阶抗锯齿位图、图片编码为透明游程格式，并校验本地多语言字典键完整性：

:::tabs
@tab 字体打包与验真
```powershell
cargo run -p liuli-fontpack --locked -- pack
cargo run -p liuli-fontpack --locked -- verify --project apps/alarms/assets/fonts.toml
```
@tab 游程图片编码
```sh
cargo run -p liuli-sim --bin liuli-image --locked -- logo.ppm apps/my-app/assets/logo.l565 --v2 --rle --chroma-key F81F
```
@tab 多语言静态生成
```powershell
python tools/liuli-i18n.py --input design/locales/ --output src/i18n_gen.rs --default-locale en --check
python tools/liuli-i18n.py --self-test
```
:::

### 离线设计协同与热区门禁

自动校检设计令牌对比度、转换布局原型、拦截小于三十二像素的触摸热区并在主机比对五六五量化像素差异：

```powershell
# 1. W3C Tokens -> Rust 常量（同步校检对比度）
python tools/liuli-figma.py tokens --input tokens.json --output src/tokens_gen.rs --strict

# 2. Figma Auto-Layout JSON -> ViewBuilder 视图代码
python tools/liuli-figma.py compile --input screen.json --output src/screen_view.rs --frame MainScreen

# 3. 检查节点数上限与 >= 32 px 触控热区
python tools/liuli-figma.py lint --input screen.json --profile default --min-touch 32 --strict --json

# 4. 量化为 RGB565 后执行设计图与真机截屏像素比对
python tools/liuli-figma.py diff --expected ref.png --actual sim.png --rgb565-quantize --max-mismatch-pct 0.5 --diff-out diff.png
```

### 实板触控录制与全仓回归

从开发板串口抓包抽取确定性触摸与按键事件流，并在桌面仿真器与文档系统一键完成像素与接口防腐检查：

```powershell
# 1. 从串口抓包抽取出确定性事件流（亦可直接调用 host/sim 中的 liuli-trace CLI）
python tools/export-touch-trace.py --log boards/waveshare-s3-amoled/traces/s3-long-press.serial.gz --out target/board.trace
cargo run -p liuli-sim --bin liuli-trace -- --help

# 2. 跑通桌面所有维度/多字号/实板轨迹的像素级回归
python tools/check-ui.py --screenshots target/ui-shots
```
:::

> [!NOTE]
> `liuli-trace 1` 脚本规范同时支持 `CoreTraceOp::Extension { name, args }` 扩展指令以承载特定板卡或组合扩展事件，详细见 [Trace 语法](../../replay-format.md)。

## 规范与文档校验

- 字节格式与协议：[LF4 字体规范](../../font-format.md) · [Trace 语法](../../replay-format.md) · [Figma 端到端指引](../../figma-workflow.md)
- 运行 `python tools/build-docs.py --check` 即可验证全手册模板一致性、内链及全部导出接口覆盖率。
