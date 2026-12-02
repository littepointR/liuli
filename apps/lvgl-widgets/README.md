# 琉璃版 LVGL Widgets Demo

这个应用通过琉璃的公开接口实现 Profile、Analytics 和 Shop，供布局、控件、渲染器和板级输出做交叉验证。Profile 可以编辑姓名、密码和生日。Analytics 可以按压读数、横拖数据、纵向滚动至仪表。Shop 展示堆叠图和商品状态。顶部 Color 可切换配色。

在仓库根目录运行桌面版，窗口为 800×480。加上 `-- --slideshow` 可自动滚动并轮换页面，操作标签页会接管演示。

```sh
cargo run --release -p liuli-lvgl-widgets --features desktop
```

在仓库或解压后的 SDK 根目录运行 Cortex-M4 版，打开浏览器即可操作 320×240 的来宾画面。回放模式会保存 Profile、生日弹层、Analytics、营收组选中、仪表和 Shop 六个画面。

```sh
python3 boards/qemu-m4/run.py --demo lvgl --live --open
python3 boards/qemu-m4/run.py --demo lvgl
```

琉璃回放逐像素比对 Cortex-M4 的增量绘制与同应用主机全量重绘。另有原版 LVGL 9.6.0 的 C 程序，可以在同一块模拟板运行两种分辨率，作为独立的功能和外观参照。两套实现分别使用自己的渲染器和字体。[板卡、依赖及全部 Demo](../../boards/qemu-m4/README.md) · [本应用的原始输入](traces/qemu.trace)

头像、商品图和表针来自固定版本的 LVGL Widgets Demo。打包的 RGB565 图像带 4 位透明度，内置字体另附许可证。[上游源码和原图](https://github.com/lvgl/lvgl/tree/80ca777e37a2b176770726a02e07a6fb79ef0b39/demos/widgets/assets) · [LVGL 许可证](assets/LVGL-LICENSE.txt) · [字体许可证](assets/FONT-LICENSE.txt)
