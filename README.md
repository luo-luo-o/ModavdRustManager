# ModAVD Rust Manager

一个管理本机 ModAVD 实例的 Windows x64 桌面前端。左侧连接安装目录，中间查看实例，选中一项即可启动、停止或管理它。界面用 Rust 和 egui 编写；实际操作由你已安装的官方 CLI 执行。**不含模拟器、Android 镜像或官方管理器，不会替换它们。**

## 下载 Windows 测试版

到 [v0.1.0-beta.1 预发行页](https://github.com/luo-luo-o/ModavdRustManager/releases/tag/v0.1.0-beta.1)，在 **Assets** 里下载 `modavd-rust-manager-v0.1.0-beta.1-windows-x64.zip` 和旁边的 `SHA256SUMS.txt`，不要下载自动生成的 **Source code** 当运行包。在 PowerShell 验证 ZIP 的 SHA-256，确认与清单一致后解压：

```powershell
Get-FileHash .\modavd-rust-manager-v0.1.0-beta.1-windows-x64.zip -Algorithm SHA256
```

这是测试版，不是稳定版，普通更新无需发布。原生 Windows 构建和单测不代表真实 WHPX / Android 启动或游戏兼容性已经验收。

## 第一次打开

1. **只想看看界面？** 解压 GUI 包，在解压目录打开 PowerShell，运行下面这条。此模式使用示例数据，不调用 CLI，也不能修改实例。
   ```powershell
   .\modavd-rust-manager.exe --demo --lang zh
   ```
2. **要管理真实实例？** 先按[官方安装说明](https://modavd.github.io/)准备一套可运行的 [ModAVD 整包](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1)。安装目录中应有 `tools\modavd.exe`。GUI 解压在另一个目录即可，无需覆盖官方文件。
3. 双击 `modavd-rust-manager.exe`，点 **连接安装目录**，选择 ModAVD 根目录，例如 `D:\ModAVD`。左侧从“只读演示”变成“本地 CLI”后，列表才是真实实例。也可以直接指定目录：
   ```powershell
   .\modavd-rust-manager.exe --root 'D:\ModAVD'
   ```

**不要选顶层的 `ModAVD.exe`**：那是官方图形管理器，命令行在 `tools\modavd.exe`。若根目录内有多个版本，请先确认选的是测试实例所在的安装。想每次自动连接，可设置当前用户的 `MODAVD_ROOT`，或在启动快捷方式中添加 `--root` 参数。没有可用的中文系统字体时，GUI 回退到英文；也可用 `--lang en` 手动选择英文。

## 可以做什么

| 任务 | 在界面里怎么做 |
| --- | --- |
| 查找实例 | 按名称、编号或引擎搜索，按运行状态筛选。可以手动刷新，或开启 15 秒自动刷新。 |
| 开机与关机 | 选中已关机实例，选择带窗口或无窗口启动；选中运行中的实例可停止。切换显示方式先停止再启动。 |
| 管理实例 | 新建使用 Next 引擎；已关机的实例可改名、克隆。本版不提供删除按钮：协议 2 的实例编号可被重用，不能安全地把旧列表中的一行当作永久身份；删除请用官方管理器。 |
| 查看结果 | 活动记录显示本次打开 GUI 后的操作和错误。列表刷新失败会禁用写操作，防止按旧状态误改实例。 |

创建、克隆、改名都会更改对应安装下的数据。初次体验建议用可丢弃的实例，重要数据先备份。应用不负责安装、升级、修复整包或管理 Android 内部；需要这些功能时仍用官方工具。

## 连不上时，先用只读命令确认

在 PowerShell 里将目录替换成自己的路径：

```powershell
$root = 'D:\ModAVD'
& "$root\tools\modavd.exe" --root $root --json version
& "$root\tools\modavd.exe" --root $root --json list
```

- 若使用官方独立 CLI 包，而不是整包中的 CLI，可手动配对：
  `modavd-rust-manager.exe --cli "D:\Manager\tools\modavd.exe" --root "D:\ModAVD"`。只选择你信任的官方 CLI。
- 两条命令都找不到文件：检查是不是选中了安装包的上一级目录、独立 GUI 下载目录或 Android SDK 子目录。
- `list` 成功但列表为空：这是一个可连接的安装，只是还没有实例。若与预期不符，检查根目录，不要在另一个安装里重建实例。
- `list` 已能返回实例但启动失败：在“活动记录”查看 CLI 错误和建议。Windows 虚拟化与引擎配置请按[官方文档](https://modavd.github.io/)检查；GUI 不会为你开启 Windows 功能或自动提权。
- 本版按 [ModAVD v0.55.1](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1) 与 [ModAVDManager v1.0.0](https://github.com/ModAVD/ModAVDManager/tree/v1.0.0) 的 CLI 协议 2 实现。程序先读取 CLI 协议版本，只有识别到版本 2 才允许写操作；不认识的版本不要尝试强行开机。两者版本号独立；`version` 显示管理器版本，不是整包版本。不要把 “main 文档中存在某命令” 当作旧整包已支持它。

## 从源码构建或下载 CI 包

在 Windows x64 安装 [Rust stable（MSVC 工具链）](https://www.rust-lang.org/tools/install) 和 Visual Studio Build Tools 的“使用 C++ 的桌面开发”（含 Windows SDK）。在项目目录执行：

```powershell
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo build --locked --release
.\target\release\modavd-rust-manager.exe --demo
```

[Windows desktop build](https://github.com/luo-luo-o/ModavdRustManager/actions/workflows/ci.yml) 在推送到 main 及以 main 为目标的 PR 上检查格式、单测和 Windows x64 release 编译。**默认不上传包，也不使用 Actions 缓存。** 需要下载包时，有权限的维护者可点 **Run workflow** 并勾选 **Upload a Windows x64 ZIP…**。构建成功后，在该次运行的 **Artifacts** 下载 `modavd-rust-manager-<版本>-windows-x64-<提交前缀>`，一天后到期。

解压后可运行 `Get-FileHash .\modavd-rust-manager.exe -Algorithm SHA256`，与包内 `SHA256SUMS.txt` 及该次构建摘要比对。测试使用了官方 Linux CLI 的只读输出样例，来源和复验步骤见[协议测试记录](https://github.com/luo-luo-o/ModavdRustManager/blob/main/tests/fixtures/README.md)。CI 编译和这些测试不等于 WHPX 真机启动、游戏兼容性或所有版本验收。

## 项目边界

这是独立的第三方 GUI，不是 ModAVD 官方发布，也未使用上游 Logo。与官方 CLI 的边界是进程参数、JSON 标准输出与诊断标准错误；不直接读写实例的内部配置文件。GUI 主要依赖 [egui/eframe](https://github.com/emilk/egui) 和 [rfd](https://github.com/PolyMeilex/rfd)；锁定版本见 `Cargo.lock`，Windows 包的 `THIRD-PARTY\` 含依赖声明和随 crate 提供的许可文件。[官方管理器](https://github.com/ModAVD/ModAVDManager)和[模拟器](https://github.com/ModAVD/ModAVD)的源码、许可与发布渠道独立。
