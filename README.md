# Matrix Tester

用 Rust 和 GPUI 编写的 Windows 桌面工具，逐键检查 [Vial](https://get.vial.today/) 键盘的物理开关。通过 USB 连接键盘后，程序会读取固件里的配列和当前布局选项，在屏幕上画出对应的无字键帽。

程序通过 Raw HID 读取矩阵坐标。即使两个键映射到了同一个键值，也能分别测试。Fn、层切换键和设为 `KC_NO` 的键同样可以检测。

![DZ60 模拟测试画面，已测 41 个键，ISO Enter 正在按下](examples/footer-preview.jpg)

## 快速开始

已有 `matrix-tester.exe` 时，直接运行即可。使用源码构建时，请在 Windows x64 上准备 Rust 稳定版（MSVC 工具链）、Visual Studio C++ 构建工具和 Windows SDK，然后在项目根目录打开 PowerShell。

```powershell
cargo build --release --locked
.\target\release\matrix-tester.exe
```

1. 通过 USB 连接支持 Matrix Test 的 Vial 键盘。程序会自动识别设备，无需导入 JSON 或同时启动 Vial 客户端。连接多把键盘时，用 **Next device** 切换。
2. 如果底栏显示 **Locked**，点击 **Unlock**，同时按住高亮的键，直到解锁完成。松开这些键，再开始测试。
3. 依次按下并松开每个键。**灰色**表示未测试，**蓝色**表示正在按下，**绿色**表示已完成一次按下和释放。可以同时按多个键。
4. 右下角显示已测键数和百分比，底栏上边框显示进度。达到 **100%** 后，当前配列中的每个有效矩阵位置都已触发并释放。点击 **Reset** 可重新测试。

连接或重置时已经按住的键，松开后需要再按一次。切换设备会清空当前进度。

> **系统快捷键仍然生效。** 按 Win 可能打开开始菜单。窗口失焦后，程序最多再用 500 毫秒确认已按下的键是否松开，期间新按的键不计入进度。返回窗口时会再次核对尚未松开的键。

## 离线预览配列

没有实体键盘也可以查看配列。使用 `--preview` 加载 Vial 的 **Load dummy JSON** 所用的键盘定义文件。预览模式不会打开 USB 设备，也不会修改键盘设置。

```powershell
# 查看内置的 65% 示例
.\target\release\matrix-tester.exe --preview

# 查看 Corne 的分体布局和旋转拇指键
.\target\release\matrix-tester.exe --preview .\examples\vial\corne.json

# 同一份 DZ60 定义，分别预览默认 ANSI 和 ISO 回车加分裂空格
.\target\release\matrix-tester.exe --preview .\examples\vial\dz60.json
.\target\release\matrix-tester.exe --preview .\examples\vial\dz60.json 157
```

文件名后的数字是十进制 Layout Options，省略时为 `0`。具体含义取决于键盘定义。仓库收录了 [7 款键盘的原始 JSON、来源和选项示例](examples/vial/README.md)。

<details>
<summary>查看 Alice、Corne、ErgoDox EZ、Planck、DZ60 和 Keychron 的配列对照图</summary>

![7 款键盘的 8 种配列预览](examples/vial/gallery.png)

</details>

## 兼容性与限制

- 实机测试支持 Vial 协议版本 3–6，需要固件开放矩阵读取功能。仅支持 VIA 或普通 USB HID 的键盘无法使用实机模式。
- 如果在 Vial 里更改了分裂空格、回车等布局选项，重新连接键盘即可加载新配列。ISO 回车按一个键计数，阶梯 Caps Lock 显示为完整矩形。编码器的旋转方向不计入总数。
- **Waiting for USB** 表示尚未发现兼容设备。检查 USB 数据连接，并确认 Vial 客户端能识别这把键盘。若显示 **Matrix exceeds Vial's report limit**，说明矩阵超出了当前实现支持的单个报告容量。
- 工具轮询固件消抖后的矩阵快照。极短的触发可能漏检，100% 覆盖率也不能排除偶发连击或机械抖动。

## 开发与验证

```powershell
# 运行自动化测试，无需连接键盘
cargo test --release --locked

# 打开 GPUI 配列对照窗口，关闭窗口后结束测试
cargo test --release --locked vial_gallery -- --ignored
```

[配列回归测试](src/vial_samples.rs) 遍历 300 组选项组合，用模拟矩阵逐键检查按下、释放和进度统计。实机验证使用了 XS60 V1.5，包括分裂空格配列。其他样本的覆盖范围为离线解析、绘制和模拟按键。
