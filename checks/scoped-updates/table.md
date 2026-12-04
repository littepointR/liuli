# 共享选中字段的表格

Mono 的 Vis 页、Showcase 的 TableFlex、文档站的交互表格各用一个 `Option<u16>` 字段表示选择。行的背景、子标签前景、按压和圆角由控件库处理。新增行使用相同的状态源。页内字段通过完整源地址读取，零与第一行也有不同的状态键。

```rust
const TABLE: liuli_widgets::SelectableTable =
    liuli_widgets::selectable_table!(VIS_TABLE_BASE, 2, VisInputs::SelectedRow.source());

// 声明表格
TABLE.show(ui, values, &columns, &rows, row_height, theme)?;

// 处理业务事件
if let Some(row) = TABLE.row_action(rows.len(), event) {
    return VisInputs::SelectedRow.set(model, Some(row));
}
```

普通静态表格继续使用 `data_table`。可绑定表格使用同一套行键、表格布局和状态样式。选择器按最后一次成功提交的字段值和本帧新值判断该键所属的行是否变化。同帧更改主题时，页面使用新主题完整挂载。带自绘前景的容器可能在其子节点之上发出命令，引擎仍对该容器保守回退。

## 实际调用与画面

库外测试挂载两个独立的八行单列表格。每个表有自己的选中字段、16 个绑定。测试对每个批次使用独立旧式 `data_table` 做完整声明，逐像素比较。另一次只在诊断副本中插桩，记录实际进入选择器和执行输出的所有键。

| 输入批次 | 检查的候选绑定 | 求值的输出 |
| --- | ---: | ---: |
| 第一张表从空选中到第 1 行 | 16 | 2 |
| 第一张表从第 1 行切换至第 8 行，同时写另一个字段 | 16 | 4 |
| 两张表同帧分别切换到另一行 | 32 | 8 |
| 两个选中值相同，仅修改第三个无视觉订阅字段 | 0 | 0 |
| 两个表都清空选中，随后写入两个不可见索引 | 32 / 32 | 4 / 0 |

每个受影响行有一个行面和一个标签输出。选中字段会检查这张表的所有候选绑定，候选检查成本随已挂载的行数增长。插桩还验证了实际执行的每一个键，另一个表的源只在其自身选中改变时参与调度。[逐批计数和键](results/table-routing.csv) · [诊断副本原始输出](results/table-probe.log)

独立三行、双列表格的最后一行带底部圆角。测试让选中跨越行、清空、重复、越界并进行六次真实触摸，局部与旧式表格的完整画面一致。测试中曾出现两个实际回退。末行只更换填充色时，`SmoothRoundedRect` 被旧命令白名单拒绝。手指抬起时，旧交互检查拒绝所有有子节点的行。当前实现允许无侧表的圆角命令与普通行面进行相应处理，并继续核对命令类型、边界、子节点、自绘、动效和焦点。触摸自绘容器仍然回退，带显式按下色和禁用色的状态优先级通过独立测试。[圆角命令诊断](results/table-rounded-red.log) · [按下、抬起回退反例](results/table-pointer-red.log)

[公开消费者及原始输入](../../crates/widgets/tests/selected_table.rs) · [四项回归日志](results/table-tests.log)

文档站新回放覆盖 31 个示例和 7 种显示配置，共 4,156 个帧批次。同时执行强制完整、路由和站点实际加载的 WASM，分别比对完整 RGB565 和 OLED 反白区域。另按旧轨迹回放 4,097 帧，逐条比对输入、时刻、画面 SHA-256 及反白区域。新增表格实触摸中有 16 次改变选中颜色、完整参考构建而增量零构建。256×144 和 296×152 的 8 次选中回退到了完整构建，诊断定位到首个变色标签的文字命令裁剪范围越过标签布局矩形。当前事务按叶的可见矩形标脏，以完整构建覆盖越界像素。[逐帧原始输入](results/doc-wasm.csv) · [发布文件](results/doc-wasm-artifact.tsv) · [旧轨迹比对](results/doc-original-input.tsv)

从仓库根运行以下命令可复现。

```sh
cargo test --offline --release -p liuli-widgets --features design-system,output-routing --test selected_table
python3 checks/scoped-updates/table-probe.py
python3 checks/scoped-updates/check-site.py
```
