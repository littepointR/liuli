# 属性级提交的双板验收

引擎在同一次声明中取得布局输入、标签文字和滑块值。布局输入按值相等时，引擎先检查全部已挂载属性，再发布文字和绘制命令的变更。温度文字复用原有文字命令。亮度复用轨道命令，改写指示条和滑块两条命令。布局输入、换行、文字度量、文字存储长度或绘制命令数量变化时，当前模型进入完整的整页提交流程。

验收使用工作区基线 `90934982d0b18996f2211d77fe419f4f418edeb8` 上的引擎改动。A 列取自[前一轮双板对照](../local-update/README.md)。本次的 [回放应用](src/lib.rs) 从普通 `Engine::try_message` 进入，每个消息对应[同一条轨迹](../local-update/trace.csv)中的一个帧批次，批内业务事件依次执行。两轮使用相同的容量、字体、显示路径及呈现边界。原页面档运行实际 Dashboard 和 Settings 的页面内容，主机的 Terminal 回归覆盖带页签和页脚的完整应用。

## 时间与空间

以下是原页面档的毫秒数。构建自输入分发前计时，整帧计至呈现完成。每格来自 30 次独立的无采图回放，各输入、规模以及传输和换帧等待的 P50、P95、最坏值见[逐帧统计](results/timing-summary.csv)。

| 板与输入 | A 构建 P50 | 引擎 C 构建 P50 / P95 / 最坏 | A 整帧 P50 | 引擎 C 整帧 P50 |
| --- | ---: | ---: | ---: | ---: |
| U545 温度 23.1→23.2 °C | 1.405 | 0.1224 / 0.1226 / 0.1226 | 2.053 | 0.777 |
| U545 亮度 65→70% | 1.412 | 0.1117 / 0.1119 / 0.1119 | 2.853 | 1.565 |
| H743 温度 23.1→23.2 °C | 0.528 | 0.0436 / 0.0439 / 0.0440 | 17.782 | 17.784 |
| H743 亮度 65→70% | 0.574 | 0.0418 / 0.0425 / 0.0428 | 17.782 | 17.783 |

H743 的每帧呈现仍受 LTDC 换帧时序约束。U545 原 Dashboard 的窄标签裁掉了温度末位，这次温度变化传输 0 字节。紧凑场景覆盖可见末位更新。原 Settings 的亮度变化实际传输 23 个 OLED 数据字节，观测到 4 次 STOP。

生产 ELF 按 U545 的 `opt-level=s` 和 H743 的 `opt-level=3` 构建。Flash 为装载映像跨度，静态 RAM 按链接符号核算，栈为生产固件回放的实测高水位。差值均相对上一轮 A。

| 板 | Flash 字节 | 静态 RAM 字节 | 栈峰值字节 |
| --- | ---: | ---: | ---: |
| U545 | 177176（+3972） | 32364（+24） | 7812（+848） |
| H743 | 240772（+7824） | 71560（+24） | 7576（+868） |

这组数据支持在两板上采用 C，同时保留 A 回退。U545 使用单命令缓冲。此次回放实测命令池峰值分别为 39 和 99，动态文字池峰值均为 34 字节。峰值及操作计数取自单独的计数构建。[三种生产映像的空间对照](results/production-memory.csv)

## 一致性与事务

- 每板跑 26 帧 × 3 种规模。U545 为 10 控件、40 控件和原页面，H743 为 10 控件、100 控件和原页面。计数与计时固件各采图一轮，共 312 个检查点。每次对照 U545 的完整 1024 字节或 H743 的完整 800×480 RGB565 前缓冲。[逐帧 SHA-256](results/verified-frames.csv)
- 各板每组另跑 30 次无采图计时，共 4680 个稳态样本。所有对应样本的呈现次数、发送像素、回放命令、DMA 上传、修复像素及 OLED 数据字节和 STOP 数均与 A 相同。两板所有规模的稳定温度、亮度帧都为 0 个重新声明节点、0 个保留节点复制、0 次整树绘制遍历。跨文字长度、换页、换行及亮度 0% 的命令边界按预期回退。[U545 原始数据](results/u545) · [H743 原始数据](results/h743)
- [独立 Cargo 消费者](../capacity-consumer/tests/property_scene.rs)使用公开接口驱动两个标签和两个绑定滑块，在它们之前插入五个普通滑块。检查局部提交与全量构建的绘制命令相等，最后一个属性溢出时旧场景完整，重试只重新提交视图。另用原始 PointerDown / PointerMove 验证稳定拖动时布局构建次数不变，联动的第二个滑块收到新值。独立消费者从本轮打包的 crate 构建，单缓冲和 layers 配置均通过。
- 主机的 Settings / Terminal 增量回归通过，包括 1000 步输入和三组固定种子的 2048 步输入、DMA 与连发。SDK 模板使用本轮打包的 crate 经过容量规划及离线无窗口预览，得到 5 节点、3 层、3 个文字槽并呈现到第 2 帧。
- H743 和 U545 均已恢复测试前固件，分别完整读回 2 MiB 和 512 KiB 比对成功。[H743 恢复记录](results/h743/restore.json) · [U545 恢复记录](results/u545/restore.json)

## 复核

在仓库根运行 `python3 checks/property-replay/verify.py` 可用归档的原始读回、前一轮完整画面哈希及 A 的逐样本数据复核结果。每块板的探针日志、原始 CSV 及无损读回都在对应板目录中。六个实测 ELF（本地归档 `results/firmware.tar.gz`，未入库） 的 SHA-256 记在各板相应的 JSON 中。

本目录的 results 保留上一版场景属性引擎的记录。当前回放入口使用已迁移的 Settings。下面的环境变量将本轮采集写入 [workspace-output](../workspace-output/README.md)，前一轮数据保存在 [general-output](../general-output/README.md)。只支持 i16 的上一轮采集保存在 [routed-replay](../routed-replay/README.md)。以下命令会从原始 A 的板端读回还原 oracle，并复核原先保存的完整帧哈希。回放夹具只在导出的源码副本中加入测试用换行和单位开关、操作计数与总线观测。

```sh
export LIULI_REPLAY_RESULTS=checks/workspace-output/results
python3 checks/property-replay/replay.py prepare
for board in u545 h743; do
  for pass in counts timing production; do
    python3 checks/property-replay/replay.py build "$board" c "$pass"
  done
done
```

采集入口是 `replay.py collect BOARD --modes c --backup FILE`。使用匹配当前实板内容的完整 Flash 备份，H743 的 `LIULI_PROBE_PYTHON` 指向已安装 pylink 的 Python。采集脚本核对芯片和原始映像，每块板结束后恢复、完整读回并比对。运行 `replay.py archive` 会核对本机 ELF 与采集记录的哈希，再归档这六个文件。
