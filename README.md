# ModAVD Rust Manager

在 Windows x64 上管理本机 ModAVD 实例的 Rust 桌面前端。界面参考[官方 FlutterUI](https://github.com/ModAVD/ModAVDManager/tree/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter)的实例工作区；真正的操作由你信任的官方 CLI 执行。**不含模拟器、Android 镜像或官方管理器，也不替换它们。**

## 下载安装

到 [Releases](https://github.com/luo-luo-o/ModavdRustManager/releases) 下载最新已发布的 Windows x64 测试版 ZIP 和对应的 `SHA256SUMS.txt`。不要把 GitHub 自动生成的 **Source code** 当成安装包。在 PowerShell 用 `Get-FileHash <ZIP 文件路径> -Algorithm SHA256` 计算摘要，与发布页的清单比对后再解压。旧版与本分支的界面和功能可能不同。

## 第一次连接

1. 先按[官方安装说明](https://modavd.github.io/)准备一套可运行的 ModAVD。以下以 [ModAVD v0.55.1 整包](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1)为例，安装目录下应有 `tools\modavd.exe`。
2. 将本程序解压在另一个目录，不覆盖 ModAVD 任何文件。双击 `modavd-rust-manager.exe`，打开连接面板，浏览并选择 **ModAVD 根目录**（如 `D:\ModAVD`），再连接。
3. 如果连接后列表为空，该安装还没有实例，或选错了根目录。**未连接时不会展示任何模拟实例。** 查询失败与真实空列表是不同状态，先查看错误再继续。

也可从 PowerShell 直接指定：

```powershell
.\modavd-rust-manager.exe --root 'D:\ModAVD'
```

**不要选安装根目录的 `ModAVD.exe`**：那是官方图形管理器。命令行程序在 `tools\modavd.exe`。使用官方独立 CLI 包时可显式配对：

```powershell
.\modavd-rust-manager.exe --cli 'D:\Manager\tools\modavd.exe' --root 'D:\ModAVD'
```

只选择你信任的官方程序。可用当前用户的 `MODAVD_ROOT` 或快捷方式指定默认路径；有需要时用 `--lang zh` 或 `--lang en` 指定语言。系统缺少可用的中文字体时，可切换至英文。

## 可以做什么

| 入口 | 用途 |
| --- | --- |
| 模拟器 | 搜索、筛选和排序真实实例；使用表格或卡片查看，选中后查看详情。窗口较窄时会收起部分列，没有上报的数据用占位显示。卡片不显示实时画面。 |
| 实例操作 | 新建 Next 实例；可对已关机实例改名和克隆，按需带窗口或无窗口启动；对运行中的实例发出停止请求。状态未知、刷新失败或不满足前置条件时不允许写操作。 |
| 引擎组件 | 按需读取 CLI 的组件状态；区分已安装的 SDK 部件与单独的可选组件，不安装或切换引擎。 |
| 存储空间 | 按需扫描选定的安装目录，显示各类别及实例的已分配磁盘空间。扫描不完整时不要把统计值当成精确总量。 |
| 任务中心、诊断与日志 | 查看本次打开后发起的操作及错误，按需运行只读的环境诊断。 |
| 设置 | 切换浅色、深色或跟随系统；连接后可开启每 15 秒刷新实例列表。 |

请先用可丢弃的实例体验写操作，重要数据先备份。本版不提供删除实例功能：协议 2 的实例编号可被再次使用，不能把旧列表的一行当成永久身份。本程序也不负责安装、升级、修复 ModAVD，不自动提权，不代为开启 Windows 功能。需要这些能力时请使用官方工具。

## 连不上时怎么查

替换下面第一行的根路径，在 PowerShell 运行只读命令：

```powershell
$root = 'D:\ModAVD'
& "$root\tools\modavd.exe" --root $root --json version
& "$root\tools\modavd.exe" --root $root --json list
```

- 找不到命令：检查是否误选了安装包的上一级目录、独立 GUI 所在目录或 Android SDK 子目录。
- 连接失败：本程序按 [ModAVD v0.55.1](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1) 与 [ModAVDManager v1.0.0](https://github.com/ModAVD/ModAVDManager/tree/v1.0.0) 的 CLI 协议 2 实现。启动时先确认协议版本。不认识的版本不能连接。CLI 的版本号和整包的版本号不一样；不要把新文档里的命令当作旧整包已支持。
- 能列出实例，但开机失败：查看 **任务中心** 或 **诊断与日志**中的报错。按[官方文档](https://modavd.github.io/)检查主机的虚拟化和引擎配置。

## 从源码构建

在 Windows x64 安装 [Rust stable (MSVC)](https://www.rust-lang.org/tools/install)，并安装 Visual Studio Build Tools 中的「使用 C++ 的桌面开发」（含 Windows SDK）。在项目目录运行：

```powershell
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo build --locked --release
.\target\release\modavd-rust-manager.exe --root 'D:\ModAVD'
```

[Windows desktop build](https://github.com/luo-luo-o/ModavdRustManager/actions/workflows/ci.yml) 检查格式、运行单测、构建 Windows x64 版；默认不上传包。有仓库权限的维护者可以手动触发并选择上传 ZIP。解压后可用 `Get-FileHash .\modavd-rust-manager.exe -Algorithm SHA256` 对照包内清单验证 EXE。

协议测试使用官方 CLI 的只读输出，见[测试记录](tests/fixtures/README.md)。在 Linux 上还用原版 ModAVDManager 1.0.0 CLI 实际查询了隔离目录的组件和磁盘占用；该查询未启动模拟器。[FlutterUI 对照记录](docs/flutter-parity-validation.md)区分源码比对、界面测试和 Windows 环境的验证范围。**Linux 单测、Windows 交叉编译或 CI 均不能代替 Windows 实机的 WHPX、Android 或游戏验收。**

## 项目边界

这是独立的第三方 GUI，不是 ModAVD 官方发布，也未使用上游 Logo。通过进程参数、JSON 输出和错误信息调用官方 CLI，不直接修改实例的内部配置。依赖 [egui/eframe](https://github.com/emilk/egui) 和 [rfd](https://github.com/PolyMeilex/rfd)；锁定版本见 `Cargo.lock`。Windows 包内的 `THIRD-PARTY/` 收录依赖声明与随包提供的许可文件。[官方管理器](https://github.com/ModAVD/ModAVDManager)和[模拟器](https://github.com/ModAVD/ModAVD)的源码、许可与发布渠道独立。
