# 真实页面逐帧回放

这个独立消费者直接实例化 LVGL、Mono 和独立主题应用。每个场景启动两个引擎，送入相同的原始按键、指针、文本和定时输入。对照引擎关闭局部提交，继续用原应用声明创建完整页面。观察器统计自适应页面实际调用的 `App::resolve_layout` 和 `App::paint_model`。每一帧还比较两边完整命令序列，以及每一个 RGB565 像素。库内的普通控件 painter 不计入 `routed_model_paint_keys`。

CSV 的 `messages` 按实际调用顺序记录送进 `App::update` 的业务消息，包括键和值。`model` 记录该场景操作的公开业务字段，`page`、`focus` 和 `scroll` 分别记录当前页、焦点和按键排序的滚动偏移。每个检查点同时核对局部更新与完整重建的这些结果。

将同一版检查程序用于新旧源码，分别保存输出后，运行 `python3 checks/demo-migration/compare-replay.py before.csv after.csv`。同一命令也可以对比两个 Web 构建产生的 `doc-wasm.csv`。

从仓库根运行两个配置可以复现 16 个场景、302 帧的记录。两个配置均允许 32 个源和 32 个绑定，分别打开 8 个动画槽和关闭动画槽。[原始输入、调用计数与逐帧结果](../results/apps-input.csv)

```sh
for animations in 8 0; do
  LIULI_MAX_OUTPUT_SOURCES=32 LIULI_MAX_PROPERTY_BINDINGS=32 \
  LIULI_MAX_ANIMATIONS=$animations \
  cargo run --offline --release --manifest-path checks/demo-migration/app-replay/Cargo.toml
done
```

单独的 Mono 回放使用应用与 U545 的容量计划，包括 58 个节点、10 个绑定、32 个源、277 条命令和 1 个采样序列槽。为重放相同的拖动操作，主机打开了指针输入。10 个 Mono 场景共 86 帧通过命令和像素核对，其中 21 帧完整对照构建页面、局部提交跳过页面构建。这些是主机调用计数。板端耗时和固件内存单列于上级实验记录。[规划输出](../results/apps-plans.txt) · [使用的环境变量](../results/mono-plan.env) · [86 帧原始数据](../results/mono-plan-input.csv)

```sh
(
  set -a
  . checks/demo-migration/results/mono-plan.env
  set +a
  cargo run --offline --release --manifest-path checks/demo-migration/app-replay/Cargo.toml -- mono
)
```

| 场景 | 帧 | 实际调用 |
|---|---|---|
| LVGL Profile 经验滑块 | 32、48、64 ms | 每帧同时更新数值和百分比，0 次页面构建、0 次模型 painter，对照每帧分别为 1、3 |
| Mono 数值编辑器 | 48 ms | 只调用键 303 的数值框 painter |
| Mono 网络编辑器 | 32 ms | 只调用键 307 的 IPv4 painter |
| Mono spinner、进度与 gauge | 144 至 368 ms，每 32 ms 一帧 | 8 帧都跳过页面构建，7 帧没有调用任何模型 painter。176 ms 时，按下反馈结束，徽标按钮键 110 的命令数从 3 降到 2。完整命令回退调用了键 108 的 cursor painter |
| Mono 双行表格 | 64 ms | 选择从第一行移到第二行时回退完整构建。事件只公布原选中行和新选中行 |
| Mono 波形 | 32 ms | Sparkline 与波形共用既有样本缓冲，本次追加的绘制事务回退完整构建 |

`scene_commits` 包含输入反馈和定时提交。一次输入可触发多个提交。新回放中的 `routed_layout_passes` 和 `full_layout_passes` 统计两边进入完整布局的次数。历史 CSV 的 `routed_page_builds` 和 `full_page_builds` 统计当时的页面构建调用。逐帧保留的 `routed_model_paint_keys` 可区分单叶自绘和后续输入反馈引起的重绘。

临时插桩记录了 Mono 按钮、进度条和 gauge 的采样键。插桩只存在于独立诊断副本。[动画采样与命令数量原始日志](../results/mono-animation-probe.log)
