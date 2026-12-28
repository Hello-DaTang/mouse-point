# Mouse Point

一只追着鼠标跑的黑猫，献给喜欢在桌面养猫的 Windows 用户。

![黑猫跟着指针转身、追赶、抬爪、翻滚，最后把尾巴圈起来睡觉](preview.gif)

移动鼠标，黑猫会跟着走，距离拉大时会跑起来。试着用鼠标画个圈，它会先转头，再转身，尾巴跟着摆过去。停下来，它会坐好，抬头看着指针。

## 拍爪和翻滚

![从左到右依次是不同按键的拍爪、长按后松开、滚轮翻滚](gestures.gif)

左边的小猫依次演示左键、右键和中键，中间演示长按后松开，右边演示滚轮翻滚。

| 操作 | 小猫的反应 |
| --- | --- |
| 轻点左键或右键 | 抬起对应一侧的前爪，俯身向前拍一下 |
| 按鼠标中键，或同时按下左右键 | 双爪一起拍 |
| 按住按键 | 保持举爪，拖动时继续跟随，松开再拍下去 |
| 滚动滚轮 | 收起四爪、卷起尾巴，团成一团翻个跟头，落地后站稳 |

Windows 指针变成转圈或箭头旁带圈时，它会连续翻滚，忙完就收住最后一圈。长按举爪优先。快速晃动鼠标会让它晕头转向，闲下来约 5 秒就会趴下睡觉。

## 下载与运行

**[下载 Windows x64 单文件版](https://github.com/Hello-DaTang/mouse-point/releases/latest/download/mouse-point.exe)** · [ZIP 压缩包](https://github.com/Hello-DaTang/mouse-point/releases/latest/download/mouse-point-windows-x64.zip) · [版本说明](https://github.com/Hello-DaTang/mouse-point/releases/latest)

支持 Windows 10 1803 及以上版本和 Windows 11（x64）。双击 `mouse-point.exe` 即可运行，无需安装。升级时先从托盘退出旧版，再替换程序。

在任务栏通知区域找到猫头像，左键暂停或继续，右键调整大小、切换省电模式或退出。图标可能收在托盘的上拉菜单里。

程序以普通用户权限运行，单实例、单进程，保留系统指针。设置仅在本次运行期间有效。退出后可以直接删除文件。

程序未做代码签名。可在 PowerShell 里运行 `Get-FileHash .\mouse-point.exe`，将结果与[对应版本的 SHA-256 校验值](https://github.com/Hello-DaTang/mouse-point/releases/latest/download/SHA256SUMS.txt)比对。

## 跟随与性能

![沿圆形轨迹行走时的转身特写](turn.gif)

黑猫用 Rust 实时绘制。头、躯干和尾巴各有自己的朝向，耳朵、眼睛和四爪的位置随角度连续变化。上图把镜头固定在猫身上，方便看清它转过一整圈的动作。

猫和点击位置彼此独立。Windows 照常处理指针和点击，猫在一扇透明、点击穿透的小窗口里追赶。程序只在本机读取指针位置、系统光标样式和鼠标输入，既不读取键盘，也不保存轨迹或联网。忙碌动作识别 Windows 标准等待和后台工作指针。网页或应用在内容区自行绘制的加载圈不会触发它。

| 场景 | 目标帧率 |
| --- | ---: |
| 走跑、转身、挥爪、翻滚、眩晕 | 60 FPS |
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
| 毛色、表情和肢体动画 | [art.rs](src/art.rs) · [face.rs](src/art/face.rs) · [body.rs](src/art/body.rs) |
| 窗口、DPI 和刷新调度 | [src/desktop/mod.rs](src/desktop/mod.rs) |
| 鼠标事件与托盘 | [input.rs](src/desktop/input.rs) · [tray.rs](src/desktop/tray.rs) |
| 透明位图与系统图标 | [surface.rs](src/desktop/surface.rs) |
| 生成演示动画 | [preview.rs](examples/preview.rs) · [turn.rs](examples/turn.rs) · [gestures.rs](examples/gestures.rs) |

在 Windows 上运行以下命令可以复测渲染开销。测试使用模拟轨迹，在真实的分层窗口上绘制，不会移动你的鼠标。每档持续 4 秒。CPU 以一个逻辑处理器为 100%，内存为测试进程的工作集。结果包含绘制和窗口更新，未计入桌面合成器和真实鼠标的输入负载。

```powershell
cargo test --locked --release --bin mouse-point measure_overlay -- --ignored --nocapture
```

在其他平台运行 `cargo test --lib --locked` 可以检查跟随逻辑和动画帧。预览使用程序自身的矢量绘制代码，演示中缩短了入睡前的等待时间。
