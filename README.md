# ModAVD Rust Manager

用于 Windows、macOS 和 Linux（Wayland / X11）的 Rust 桌面前端，管理本机 ModAVD 实例。界面参考[官方 FlutterUI](https://github.com/ModAVD/ModAVDManager/tree/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter)的实例工作区；真正的操作由你信任的官方 CLI 执行。**不含模拟器、Android 镜像或官方管理器，也不替换它们。**

## 下载安装

先在 [Releases → Assets](https://github.com/luo-luo-o/ModavdRustManager/releases) 选 **Rust GUI** 包，不要下载 GitHub 自动生成的 Source code。文件名包含版本、系统和 CPU 架构。旧版 beta.1／beta.2 只有 Windows x64；其他系统请选列出对应包的版本。

| 你的电脑 | GUI 附件后缀 | 解压后怎么打开 |
| --- | --- | --- |
| Windows x64 / ARM64 | `windows-x64.zip` / `windows-arm64.zip` | 在独立目录解压，运行 `modavd-rust-manager.exe`。 |
| Mac（Intel / Apple Silicon） | `macos-x64.zip` / `macos-arm64.zip` | 双击 ZIP 解压，再打开 `ModAVD Rust Manager.app`；可移入“应用程序”。 |
| Linux x86_64 / aarch64 | `linux-x64.tar.gz` / `linux-arm64.tar.gz` | 用 `tar -xzf <包名>.tar.gz` 解压，进入解出的目录，运行 `./bin/modavd-rust-manager`。Wayland 和 X11 不用分开下载。 |

请在解压前核对 SHA-256。Windows 在 PowerShell 执行 `Get-FileHash -Algorithm SHA256 <包文件路径>`；macOS 执行 `shasum -a 256 <包文件路径>`；Linux 执行 `sha256sum <包文件路径>`。将结果与同一 Release 的 `SHA256SUMS.txt` 中**同名文件**的值对照。Mac 包只有本地完整性（ad-hoc）签名，未经 Apple Developer ID 签名或公证；校验不通过或来源不明时不要打开，也不要关闭系统安全设置。

**GUI 有包，不代表上游在该架构提供了模拟器。** [官方 CLI v1.0.0](https://github.com/ModAVD/ModAVDManager/releases/tag/v1.0.0) 提供 Windows x64、macOS ARM64 和实验性的 Linux x64 附件；[ModAVD v0.55.1 整包](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1) 的运行包是 Windows x64。在 Windows ARM64、Intel Mac、Linux ARM64 上，本项目提供对应架构的 GUI，但不代发兼容 CLI 和引擎，也不承诺能启动 Android。没有匹配的上游环境时，打开 GUI 不会产生实例。

## 第一次连接

1. 先按[上游安装说明](https://modavd.github.io/)准备好**可在本机运行**的官方 CLI 和 ModAVD 实例根目录。CLI 是命令行程序；根目录是安装／保存实例的目录，二者可以分开。本项目不会下载、配置或替换它们。
2. 启动本程序，在连接面板选择真实安装根目录。若 CLI 单独安装，使用其**绝对路径**和对应根目录配对。Windows 的 CLI 是 `tools\modavd.exe`，macOS 的 CLI 是 `tools/modavd`；不要选成同包中的 `ModAVD.exe` 或 `ModAVD.app`，它们是上游 GUI。Linux 安装根下可发现 `tools/modavd` 或名为 `modavd` 的 CLI。不从系统 PATH 随机找程序。只选择来自可信来源的官方 CLI；协议检查不验证发布者身份。
3. 连接后空列表表示选定的安装中没有实例；连接失败则先查诊断，不会用模拟实例填表。可以使用 `--lang zh` 或 `--lang en` 切换语言。

命令行示例（路径均需换成自己电脑上的实际位置）：

```powershell
# Windows：使用整包中的 CLI
.\modavd-rust-manager.exe --root 'D:\ModAVD'
```

```sh
# macOS：独立 CLI + 实例根；当前目录含解出的 .app
open "./ModAVD Rust Manager.app" --args --cli "/absolute/path/to/official-package/tools/modavd" --root "/absolute/path/to/ModAVD"

# Linux：在解压后的目录中运行
./bin/modavd-rust-manager --cli "/absolute/path/to/modavd" --root "/absolute/path/to/ModAVD"
```

Linux 请从**图形桌面会话**启动。Wayland 与 X11 共用一个二进制，由当前会话决定使用哪套显示连接；只有纯 SSH／TTY、没有显示服务时不会弹出窗口。打不开目录选择器时，请检查桌面已安装并运行 `xdg-desktop-portal` 及适合该桌面的 portal 后端；也可用上面的路径参数连接。这里说的是管理器窗口；Android 模拟器自己的窗口由上游引擎绘制，可能仍需 X11 或 XWayland。

## 可以做什么

| 入口 | 用途 |
| --- | --- |
| 模拟器 | 搜索、筛选和排序真实实例；使用表格或卡片查看，选中后查看详情。窗口较窄时会收起部分列，没有上报的数据用占位显示。卡片不显示实时画面。 |
| 实例操作 | 在上游支持时创建实例；可对已关机实例改名和克隆，按需带窗口或无窗口启动；对运行中的实例发出停止请求。状态未知、刷新失败或不满足前置条件时不允许写操作。 |
| 引擎组件 | 按需读取 CLI 的组件状态；区分已安装的 SDK 部件与单独的可选组件，不安装或切换引擎。 |
| 存储空间 | 按需扫描选定的安装目录，显示各类别及实例的已分配磁盘空间。扫描不完整时不要把统计值当成精确总量。 |
| 任务中心、诊断与日志 | 查看本次打开后发起的操作及错误，按需运行只读的环境诊断。 |
| 设置 | 切换浅色、深色或跟随系统；连接后可开启每 15 秒刷新实例列表。 |

请先用可丢弃的实例体验写操作，重要数据先备份。本版不提供删除实例功能：协议 2 的实例编号可被再次使用，不能把旧列表的一行当成永久身份。本程序也不负责安装、升级、修复 ModAVD，不自动提权，不代为开启 Windows 功能。需要这些能力时请使用官方工具。

## 连不上时怎么查

替换为真实路径，在终端直接用同一份官方 CLI 检查协议和实例列表（只读）：

```powershell
$root = 'D:\ModAVD'
& "$root\tools\modavd.exe" --root $root --json version
& "$root\tools\modavd.exe" --root $root --json list
```

```sh
# macOS / Linux
root='/absolute/path/to/ModAVD'
cli='/absolute/path/to/official-package/tools/modavd'
"$cli" --root "$root" --json version
"$cli" --root "$root" --json list
```

- 找不到命令：检查是否误选了安装包的上一级目录、独立 GUI 所在目录或 Android SDK 子目录。
- 连接失败：本程序按 [ModAVD v0.55.1](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1) 与 [ModAVDManager v1.0.0](https://github.com/ModAVD/ModAVDManager/tree/v1.0.0) 的 CLI 协议 2 实现。启动时先确认协议版本。不认识的版本不能连接。CLI 的版本号和整包的版本号不一样；不要把新文档里的命令当作旧整包已支持。
- 能列出实例，但开机失败：查看 **任务中心** 或 **诊断与日志**中的报错。按[官方文档](https://modavd.github.io/)检查主机的虚拟化和引擎配置。

## 从源码构建

安装 [Rust stable](https://www.rust-lang.org/tools/install) 和本机编译工具。Windows 需要 Visual Studio Build Tools 的 C++ 桌面工作负载与 Windows SDK（ARM64 需 ARM64 工具链）；macOS 需要 Xcode Command Line Tools；Linux 需要 C/C++ 编译器、pkg-config 以及 Wayland、X11、键盘和 OpenGL/EGL 相关库，依赖示例见 [CI 工作流](.github/workflows/ci.yml)。

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo build --locked --release
cargo run --locked --release -- --help
```

- [CI](https://github.com/luo-luo-o/ModavdRustManager/actions/workflows/ci.yml) 的构建矩阵按操作系统和架构分别编译、测试、打包。普通 CI 不保留下载附件；手动运行时勾选 `upload_packages` 可临时下载分平台包。
- 维护者发布时，使用与 `Cargo.toml` 版本一致的 `v*` 标签。详见[发布工作流](.github/workflows/release-beta.yml)；在对应运行和 Release 的 Assets 看结果，不以标签存在推断全部包已发布。
- [CLI 协议测试记录](tests/fixtures/README.md)和 [FlutterUI 对照记录](docs/flutter-parity-validation.md)是已有验证的范围。GUI 能打开、CLI 返回真实列表、模拟器能开机是三项不同的验证；CI 成功不是各平台 Android 或游戏实机验收。

## 项目边界

这是独立的第三方 GUI，不是 ModAVD 官方发布，也未使用上游 Logo。通过进程参数、JSON 输出和错误信息调用官方 CLI，不直接修改实例的内部配置。依赖 [egui/eframe](https://github.com/emilk/egui) 和 [rfd](https://github.com/PolyMeilex/rfd)；锁定版本见 `Cargo.lock`。[官方管理器](https://github.com/ModAVD/ModAVDManager)和[模拟器](https://github.com/ModAVD/ModAVD)的源码、许可与发布渠道独立。
