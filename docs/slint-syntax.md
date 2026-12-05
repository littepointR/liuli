# Slint 1.15.1：组件、绑定与回调

以下按 [Slint 1.15.1 官方文档](https://docs.slint.dev/1.15.1/docs/slint/)和同版本源码核对。以音量面板为例：滑块和面板共享一个音量值，标签根据它显示文字，用户松手时才通知应用保存。

```slint
import { Button, Slider } from "std-widgets.slint";

component Panel inherits Rectangle {
    VerticalLayout {
        padding: 8px;
        @children
    }
}

export component VolumeWindow inherits Window {
    in-out property <float> volume: 50;
    callback save-volume(float);

    Panel {
        Text { text: "音量：" + root.volume; }
        Slider {
            value <=> root.volume;
            released(v) => { root.save-volume(v); }
        }
        Button {
            text: "静音";
            clicked => { root.volume = 0; }
        }
    }
}
```

## 组件与子元素

`Panel inherits Rectangle` 让 `Panel` 以 `Rectangle` 为根元素，沿用其 `background` 等属性。`Panel { ... }` 创建实例；调用方写在大括号内的三个子元素会插到 `@children` 所在处，因此由面板内部的 `VerticalLayout` 排列。示例中的 `root.volume` 指向声明这段内容的 `VolumeWindow`。[组件、实例与 `root`](https://docs.slint.dev/1.15.1/docs/slint/guide/language/coding/file/) · [官方 `@children` 布局测试](https://github.com/slint-ui/slint/blob/v1.15.1/tests/cases/children/children_placeholder.slint)

## 属性与事件

| 写法 | 何时使用 |
| --- | --- |
| `text: "音量：" + root.volume;` | `:` 建立单向绑定。Slint 记录表达式求值时实际读取的属性；依赖变化后标记绑定，下次读取时才重新求值。表达式须无副作用。在回调中直接给 `text` 赋值会覆盖这条绑定，所以静音按钮改写的是 `volume`。[响应性与绑定覆盖](https://docs.slint.dev/1.15.1/docs/slint/guide/language/concepts/reactivity/) |
| `value <=> root.volume;` | 两端始终共享同一值，初值取右侧；拖动滑块会更新音量，点击静音也会更新滑块。右侧必须是同类型属性或结构体属性中的同类型字段，两端读写权限须兼容。[双向绑定](https://docs.slint.dev/1.15.1/docs/slint/guide/language/concepts/reactivity/#two-way-bindings) |
| `clicked => { ... }`、`released(v) => { ... }` | `=>` 定义[回调处理器](https://docs.slint.dev/1.15.1/docs/slint/guide/language/coding/functions-and-callbacks/#callbacks)。[Button.clicked()](https://docs.slint.dev/1.15.1/docs/slint/reference/std-widgets/basic-widgets/button/#clicked) 报告一次点击；[Slider](https://docs.slint.dev/1.15.1/docs/slint/reference/std-widgets/basic-widgets/slider/#callbacks) 的 `changed(float)` 报告调节过程中的值，`released(float)` 报告松开滑块或方向键时的值，适合提交最终结果。 |
| `changed volume => { ... }` | 这是语言层的[属性变化通知](https://docs.slint.dev/1.15.1/docs/slint/guide/language/coding/properties/#change-callbacks)。无论谁改了 `volume`，通知都排到下一轮事件循环；同一轮多次写入会合并，回到原值则不触发。显示派生值用 `:` 即可。 |

## 标准控件风格与明暗配色

[控件风格](https://docs.slint.dev/1.15.1/docs/slint/reference/std-widgets/style/)在编译期选定，例如 `fluent` 或 `material`；默认的 `native` 是按平台选择风格的别名。同一风格可有明暗两种配色：例如 `fluent` 默认跟随系统，`fluent-dark` 固定为深色。应用也可通过 [`Palette.color-scheme`](https://docs.slint.dev/1.15.1/docs/slint/reference/std-widgets/globals/palette/#color-scheme) 请求明暗切换（Qt 风格不支持设置）。自定义控件可绑定 `Palette.control-background` 和 `Palette.control-foreground`，沿用当前风格的控件背景与前景色。
