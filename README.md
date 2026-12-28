# Mouse Point

一只追着鼠标跑的黑猫，献给喜欢在桌面养猫的 Windows 用户。

![黑猫追着指针跑，抬爪、翻滚，最后把尾巴圈起来睡觉](preview.gif)

移动鼠标，黑猫会跟着走，距离拉大时会跑起来。左键让它挥爪，滚动滚轮让它打滚，快速来回摇鼠标会让它晕头转向。停下约 5 秒，它就会趴下睡觉。

## 运行

1. 登录 GitHub，打开 [Windows 构建记录](https://github.com/Hello-DaTang/mouse-point/actions/workflows/windows.yml?query=branch%3Amain+is%3Asuccess)，选择最近一次成功的构建。
2. 在页面底部的 **Artifacts** 下载 **mouse-point-windows-x64**，解压后双击 `mouse-point.exe`。程序适用于 Windows 10 1803 及更新版本的 x64 系统，包含 Windows 11。
3. 找到任务栏通知区域的猫头像。左键暂停或继续，右键打开菜单，可切换小、中、大三档尺寸，开启省电模式或退出。图标可能收在托盘的上拉菜单里。

程序以普通用户权限运行，单实例、单进程，保留系统指针。设置仅在本次运行期间有效。退出后可以直接删除文件。

发布包未做代码签名。解压后可在 PowerShell 里用 `Get-FileHash .\mouse-point.exe` 核对构建日志和压缩包内的 `SHA256SUMS.txt`。

## 跟随与性能

猫和点击位置彼此独立。Windows 照常处理指针和点击，猫在一扇透明、点击穿透的小窗口里追赶。程序只在本机读取指针位置和鼠标输入，既不读取键盘，也不保存轨迹或联网。

| 场景 | 目标帧率 |
| --- | ---: |
| 走跑、挥爪、翻滚、眩晕 | 60 FPS |
| 省电模式下活动 | 30 FPS |
| 坐着等待 | 12 FPS |
| 睡眠 | 4 FPS |
| 暂停 | 停止绘制并注销鼠标输入 |

显示器缩放变化时重新计算窗口大小。每帧仅更新猫所在的位图，默认 100% 缩放下为 80 × 80 像素。独占全屏应用和安全桌面可能不显示悬浮窗。

## 在 Windows 上开发

安装 Rust 稳定版（MSVC，Rust 1.88 或更新版本）以及 Visual Studio Build Tools 的“使用 C++ 的桌面开发”工作负载。在仓库目录执行以下命令。

```powershell
cargo run --locked --release
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

单独构建可用 `cargo build --locked --release`，输出为 `target\release\mouse-point.exe`。

| 想改什么 | 从哪里开始 |
| --- | --- |
| 跟随距离、惯性、动作切换 | [src/motion.rs](src/motion.rs) |
| 毛色、表情和肢体动画 | [src/art.rs](src/art.rs) |
| 窗口、DPI 和刷新调度 | [src/desktop/mod.rs](src/desktop/mod.rs) |
| 鼠标事件与托盘 | [input.rs](src/desktop/input.rs) · [tray.rs](src/desktop/tray.rs) |
| 透明位图与系统图标 | [surface.rs](src/desktop/surface.rs) |
| 生成上方的演示动画 | [examples/preview.rs](examples/preview.rs) |

在 Windows 上运行以下命令可以复测渲染开销。测试使用模拟轨迹，在真实的分层窗口上绘制，不会移动你的鼠标。每档持续 4 秒。CPU 以一个逻辑处理器为 100%，内存为测试进程的工作集。结果包含绘制和窗口更新，未计入桌面合成器和真实鼠标的输入负载。

```powershell
cargo test --locked --release --bin mouse-point measure_overlay -- --ignored --nocapture
```

在其他平台运行 `cargo test --lib --locked` 可以检查跟随逻辑和动画帧。预览使用程序自身的矢量绘制代码，演示中缩短了入睡前的等待时间。
