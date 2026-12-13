# Vial 键盘配列样本

7 个 JSON 均取自 [vial-kb/vial-qmk](https://github.com/vial-kb/vial-qmk/tree/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards)，版本为 `dd43959ae5c08d8a28d38a1acf7b04e86b14a344`。本地仅缩短文件名，下载时已用 Git blob 哈希核对原始内容。

| 本地文件 | 上游原文件 | 选项值（十进制） | 键数 | 检查项目 |
| --- | --- | ---: | ---: | --- |
| [alice.json](alice.json) | [TGR Alice](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/tgr/alice/keymaps/vial/vial.json) | 0 | 65 | 左右旋转键列、分裂空格 |
| [corne.json](corne.json) | [Corne](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/crkbd/keymaps/vial/vial.json) | 0 | 42 | 分体、旋转拇指键 |
| [ergodox.json](ergodox.json) | [ErgoDox EZ](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/ergodox_ez/base/keymaps/vial/vial.json) | 0 | 76 | 分体、双倍高度拇指键 |
| [planck.json](planck.json) | [Planck rev7](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/planck/rev7/keymaps/vial/vial.json) | 0 | 47 | MIT 正交布局，选项 2 为 48 键 Grid |
| [dz60.json](dz60.json) | [DZ60](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/dz60/keymaps/vial/vial.json) | 0 / 157 | 61 / 64 | 默认 ANSI / ISO 加分裂空格 |
| [q6-iso.json](q6-iso.json) | [Keychron Q6 ISO Encoder](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/keychron/q6/iso_encoder/keymaps/vial/vial.json) | 0 | 110 | 全尺寸、ISO Enter，编码器转动不计入按键 |
| [q0.json](q0.json) | [Keychron Q0](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/keyboards/keychron/q0/base/keymaps/vial/vial.json) | 0 | 21 | 数字键盘、双倍高度和宽度 |

![GPUI 离线预览](gallery.png)

## 单独预览

在项目根目录执行。预览不打开 USB 设备，也不会更改键盘的配列设置。

```powershell
.\target\release\matrix-tester.exe --preview .\examples\vial\alice.json
.\target\release\matrix-tester.exe --preview .\examples\vial\dz60.json 157
.\target\release\matrix-tester.exe --preview .\examples\vial\planck.json 2
```

DZ60 的选项值 157 对应 `[0, 1, 3, 5]`，依次为整退格、ISO 回车、ISO 第四排、分裂空格。单独预览时，Alice 和 Planck 原文件没有 `name` 字段，窗口内会显示通用名称 `Vial keyboard`。

## 复查

```powershell
cargo test --release vial_samples
cargo test --release vial_gallery -- --ignored
```

第一条命令解析 DZ60 的 280 组选项、Alice 和 Planck 各 8 组选项，以及另外 4 款的默认布局。每组都用模拟矩阵逐键按下和释放，检查键数、坐标是否重复及测试进度。选项组合总数包含不改变物理按键的开关，并不代表有 300 种不同的可装配键盘。

第二条命令在 GPUI 窗口中调用应用的预览绘制代码，显示图中 8 个样例。关闭窗口即可结束检查。两项测试都不验证真机通信或实际 PCB 接线。
