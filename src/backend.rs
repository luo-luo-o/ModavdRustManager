//! Thin adapter for the official ModAVDManager CLI. The CLI, not this UI,
//! owns AVD storage, lifecycle locks, validation and engine selection.
use serde_json::Value;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instance {
    /// Decimal index accepted by the CLI; not an adb serial or a view row number.
    pub id: String,
    pub name: String,
    pub status: String,
    pub running: Option<bool>,
    pub booted: Option<bool>,
    pub engine: String,
    pub busy: String,
    pub cpu: Option<u32>,
    pub memory_mb: Option<u32>,
    pub fps: Option<u32>,
    /// Only shown when the selected CLI reports dimensions or a resolution.
    pub resolution: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentRow {
    pub name: String,
    pub present: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstanceUsage {
    pub id: String,
    pub total_bytes: u64,
    pub data_bytes: u64,
    pub overlay_bytes: u64,
    pub other_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StorageReport {
    // Allocated bytes under this ModAVD root, not the drive's used capacity.
    pub total_bytes: u64,
    pub free_bytes: Option<u64>,
    pub components_bytes: u64,
    pub instances_bytes: u64,
    pub cache_bytes: u64,
    pub logs_bytes: u64,
    pub other_bytes: u64,
    pub unreadable: u64,
    pub skipped_links: u64,
    pub instances: Vec<InstanceUsage>,
}

#[derive(Clone, Debug)]
pub struct Cli {
    executable: PathBuf,
    root: PathBuf,
}

#[cfg(windows)]
const CLI_FILE: &str = "modavd.exe";
#[cfg(not(windows))]
const CLI_FILE: &str = "modavd";

type Result<T> = std::result::Result<T, String>;
const SUPPORTED_PROTOCOL: u64 = 2;
const OUT_LIMIT: usize = 4 * 1024 * 1024;
const ERR_LIMIT: usize = 16 * 1024;

fn root_marker(p: &Path) -> bool {
    p.join("sdk").is_dir() || p.join("mas-avd.json").is_file()
}

fn trusted_filename(path: &Path) -> bool {
    let file = path.file_name().and_then(OsStr::to_str).unwrap_or("");
    // On Windows ModAVD.exe at the package root is the GUI and is NOT the
    // CLI. The official standalone Windows ZIP also uses tools/modavd.exe.
    #[cfg(windows)]
    {
        file.eq_ignore_ascii_case(CLI_FILE)
            && path
                .parent()
                .and_then(Path::file_name)
                .and_then(OsStr::to_str)
                .is_some_and(|v| v.eq_ignore_ascii_case("tools"))
    }
    // APFS is usually case-insensitive: ModAVD.app/Contents/MacOS/ModAVD
    // is the graphical launcher, not a CLI. Both official macOS archives
    // place the actual command in tools/modavd.
    #[cfg(target_os = "macos")]
    {
        file == CLI_FILE && path.parent().and_then(Path::file_name) == Some(OsStr::new("tools"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        file == CLI_FILE
    }
}

fn cli_hint() -> &'static str {
    if cfg!(windows) {
        "选择 tools\\modavd.exe，而非顶层 ModAVD.exe。"
    } else if cfg!(target_os = "macos") {
        "选择官方安装或组件目录内的 tools/modavd，而非 ModAVD.app。"
    } else {
        "选择安装目录内的 tools/modavd，或独立组件中的 modavd（不是 modavd-gui）。"
    }
}

impl Cli {
    /// Accept an explicit installation root or an explicit official executable.
    /// Never search the shell's PATH or launch a GUI, script or file association.
    pub fn new(path: PathBuf) -> Result<Self> {
        if !path.is_absolute() {
            return Err("请选择绝对路径，不能使用相对路径或 PATH 命令。".into());
        }
        if path.is_dir() {
            let tools = path.join("tools").join(CLI_FILE);
            #[cfg(not(any(windows, target_os = "macos")))]
            if !tools.is_file() && path.join(CLI_FILE).is_file() {
                return Self::with_root(&path.join(CLI_FILE), &path);
            }
            return Self::with_root(&tools, &path);
        }
        if !trusted_filename(&path) || !path.is_file() {
            return Err(format!(
                "找不到官方管理 CLI：{}。{}",
                path.display(),
                cli_hint()
            ));
        }
        let parent = path.parent().ok_or("CLI 所在目录不存在")?;
        let root = [Some(parent), parent.parent()]
            .into_iter()
            .flatten()
            .find(|p| root_marker(p));
        if let Some(root) = root {
            return Self::with_root(&path, root);
        }
        if let Some(root) = std::env::var_os("MODAVD_ROOT").map(PathBuf::from) {
            return Self::with_root(&path, &root);
        }
        Err(
            "这是独立管理器，不含模拟器根目录。请指定已有 ModAVD 根目录（或设置 MODAVD_ROOT）。"
                .into(),
        )
    }

    pub fn with_root(executable: &Path, root: &Path) -> Result<Self> {
        if !root.is_absolute() || !root.is_dir() || !root_marker(root) {
            return Err(format!(
                "不是可识别的 ModAVD 安装目录：{}（应含 sdk 目录或 mas-avd.json）。",
                root.display()
            ));
        }
        if !executable.is_absolute() || !trusted_filename(executable) || !executable.is_file() {
            return Err(format!(
                "找不到官方 CLI：{}。{}",
                executable.display(),
                cli_hint()
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(executable)
                .map_err(|err| err.to_string())?
                .permissions();
            if mode.mode() & 0o111 == 0 {
                return Err(format!(
                    "官方 CLI 没有可执行权限：{}。请保留原权限重新解压可信的官方组件。",
                    executable.display()
                ));
            }
        }
        Ok(Self {
            executable: executable.to_owned(),
            root: root.to_owned(),
        })
    }

    pub fn discover(configured: Option<&Path>) -> Result<Self> {
        if let Some(path) = configured {
            return Self::new(path.to_owned());
        }
        if let Some(root) = std::env::var_os("MODAVD_ROOT").filter(|v| !v.is_empty()) {
            return Self::new(root.into());
        }
        // Keep the established Windows portable package behavior. A newly
        // downloaded Linux binary or macOS .app must not run an executable
        // simply because it was put next to the GUI; require an explicit root.
        #[cfg(windows)]
        if let Ok(exe) = std::env::current_exe()
            && let Some(root) = exe.parent().filter(|dir| root_marker(dir))
        {
            return Self::new(root.to_owned());
        }
        Err("尚未连接 ModAVD。请选择已有安装的根目录，或配置 MODAVD_ROOT。".into())
    }

    pub fn path(&self) -> &Path {
        &self.executable
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn verify_protocol(&self) -> Result<String> {
        protocol_version(&self.run(Operation::Version)?)
    }

    pub fn list(&self) -> Result<Vec<Instance>> {
        self.verify_protocol()?;
        parse_list(&self.run(Operation::List)?)
    }

    /// One report for the whole installation; let the CLI select the package's
    /// component manifest. Never download missing components from this page.
    pub fn components(&self) -> Result<Vec<ComponentRow>> {
        self.verify_protocol()?;
        parse_components(&self.run(Operation::Components)?)
    }

    /// Official allocation scanner; sparse files are measured on disk by the
    /// CLI. No per-instance subprocess or recursive GUI-side directory walk.
    pub fn usage(&self) -> Result<StorageReport> {
        self.verify_protocol()?;
        parse_usage(&self.run(Operation::Usage)?)
    }

    /// Root-level readiness is not a guarantee that every specific engine can boot.
    pub fn diagnose(&self) -> Result<String> {
        let v = self.verify_protocol()?;
        let checked = self.run(Operation::Check)?;
        describe_check(&v, SUPPORTED_PROTOCOL, &checked)
    }

    pub fn start_with_window(&self, id: &str, window: bool) -> Result<String> {
        self.act(Operation::Start { id, window })
    }

    pub fn stop(&self, id: &str) -> Result<String> {
        self.act(Operation::Stop(id))
    }
    pub fn create(&self, title: &str) -> Result<String> {
        self.act(Operation::Create(title))
    }
    pub fn rename(&self, id: &str, title: &str) -> Result<String> {
        self.act(Operation::Rename { id, title })
    }
    pub fn clone_instance(&self, id: &str, title: &str) -> Result<String> {
        self.act(Operation::Clone { id, title })
    }
    fn act(&self, op: Operation<'_>) -> Result<String> {
        op.args()?; // Reject invalid local input even before probing the executable.
        // Recheck immediately before a mutation: an external package update
        // could have replaced the CLI since the user first connected.
        self.verify_protocol()?;
        let data = self.run(op)?;
        let index = data
            .get("index")
            .or_else(|| data.pointer("/instance/index"))
            .and_then(Value::as_u64);
        let index = index.ok_or("CLI 返回了成功但缺少实例编号；请刷新确认实际状态。")?;
        let target = match op {
            Operation::Start { id, .. } | Operation::Stop(id) | Operation::Rename { id, .. } => {
                Some(id)
            }
            Operation::Clone { id, .. } => {
                if data
                    .get("source")
                    .and_then(Value::as_u64)
                    .map(|i| i.to_string())
                    .as_deref()
                    != Some(id)
                {
                    return Err("复制结果不属于所选源实例；请刷新确认实际状态。".into());
                }
                None
            }
            _ => None,
        };
        if target.is_some_and(|target| index.to_string() != target) {
            return Err("CLI 返回的实例编号与所选实例不同；请刷新确认实际状态。".into());
        }
        let mut message = format!("实例 #{index}：官方 CLI 已确认完成。");
        if let Some(warnings) = data.get("warnings").and_then(Value::as_array) {
            for note in warnings.iter().filter_map(Value::as_str).take(5) {
                message.push('\n');
                message.push_str(&display_excerpt(note, 400));
            }
        }
        Ok(message)
    }

    fn run(&self, op: Operation<'_>) -> Result<Value> {
        let args = op.args()?;
        let mut cmd = Command::new(&self.executable);
        cmd.arg("--root")
            .arg(&self.root)
            .arg("--json")
            .args(&args)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("无法启动 {}：{e}", self.executable.display()))?;
        let stdout = child.stdout.take().ok_or("无法读取 CLI 标准输出")?;
        let stderr = child.stderr.take().ok_or("无法读取 CLI 错误输出")?;
        let out = drain(stdout, OUT_LIMIT);
        let err = drain(stderr, ERR_LIMIT);
        // Read-only inventory can be retried. Never time-kill a write/create/
        // stop halfway through: these own upstream locks and may have side effects.
        let status = if matches!(
            op,
            Operation::List
                | Operation::Check
                | Operation::Version
                | Operation::Components
                | Operation::Usage
        ) {
            let since = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) if since.elapsed() < Duration::from_secs(60) => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    Ok(None) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(
                            "只读查询超时（60 秒）；请检查官方 CLI 和安装目录，然后重试。".into(),
                        );
                    }
                    Err(e) => return Err(format!("无法等待 CLI：{e}")),
                }
            }
        } else {
            child
                .wait()
                .map_err(|e| format!("无法等待 CLI，实际状态未确认：{e}"))?
        };
        // A descendant incorrectly retaining a pipe must not hang the worker.
        let stdout = capture(out)?;
        let stderr = capture(err)?;
        if stdout.truncated {
            return Err("CLI 响应超过大小限制，未据此更新界面；请检查 CLI 版本。".into());
        }
        decode(
            &stdout.bytes,
            &stderr.bytes,
            status.success(),
            &exit_label(status),
        )
    }
}

#[derive(Clone, Copy)]
enum Operation<'a> {
    Version,
    Check,
    List,
    Components,
    Usage,
    Start { id: &'a str, window: bool },
    Stop(&'a str),
    Create(&'a str),
    Rename { id: &'a str, title: &'a str },
    Clone { id: &'a str, title: &'a str },
}

impl Operation<'_> {
    fn args(self) -> Result<Vec<OsString>> {
        fn index(id: &str) -> Result<&str> {
            let i = id.parse::<u32>().map_err(|_| "无效的实例编号")?;
            if i.to_string() != id {
                return Err("实例编号必须是 CLI 返回的非负整数。".into());
            }
            Ok(id)
        }
        fn title_arg(t: &str, required: bool) -> Result<Option<OsString>> {
            let t = t.trim();
            if t.is_empty() {
                return if required {
                    Err("请输入实例名称。".into())
                } else {
                    Ok(None)
                };
            }
            if t.chars().any(char::is_control) || t.chars().count() > 128 {
                return Err("实例名称不能含控制字符，长度不能超过 128 个字符。".into());
            }
            // The official CLI accepts --flag=value. A title starting with --
            // is still *one flag value*, not another CLI option.
            Ok(Some(format!("--title={t}").into()))
        }
        let (base, title): (Vec<&str>, Option<OsString>) = match self {
            Self::Version => (vec!["version"], None),
            Self::Check => (vec!["check"], None),
            Self::List => (vec!["list"], None),
            Self::Components => (vec!["components", "status"], None),
            Self::Usage => (vec!["usage"], None),
            Self::Start { id, window } => (
                vec![
                    "start",
                    index(id)?,
                    if window { "--window" } else { "--headless" },
                ],
                None,
            ),
            Self::Stop(id) => (vec!["stop", index(id)?], None),
            // Keep the Windows UI's explicit Next choice. On other hosts the
            // installed CLI owns engine availability/defaults (e.g. Mac Classic).
            Self::Create(t) => (
                if cfg!(windows) {
                    vec!["create", "--engine", "next"]
                } else {
                    vec!["create"]
                },
                title_arg(t, false)?,
            ),
            Self::Rename { id, title } => (vec!["set", index(id)?], title_arg(title, true)?),
            Self::Clone { id, title } => (vec!["clone", index(id)?], title_arg(title, false)?),
        };
        Ok(base.into_iter().map(OsString::from).chain(title).collect())
    }
}

struct Capture {
    bytes: Vec<u8>,
    truncated: bool,
}
type CaptureReceiver = mpsc::Receiver<io::Result<Capture>>;
fn drain(mut pipe: impl Read + Send + 'static, limit: usize) -> CaptureReceiver {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = (|| {
            let mut buf = [0u8; 8192];
            let mut bytes = Vec::new();
            let mut truncated = false;
            loop {
                let n = match pipe.read(&mut buf) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    other => other?,
                };
                if n == 0 {
                    break;
                }
                let keep = n.min(limit - bytes.len());
                bytes.extend_from_slice(&buf[..keep]);
                truncated |= keep != n;
            }
            Ok(Capture { bytes, truncated })
        })();
        let _ = tx.send(result);
    });
    rx
}

fn capture(rx: CaptureReceiver) -> Result<Capture> {
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| "CLI 已退出，但输出流没有正常关闭；请刷新确认实际状态。".to_string())?
        .map_err(|e| format!("读取 CLI 输出失败：{e}"))
}

fn exit_label(status: ExitStatus) -> String {
    status
        .code()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "进程被中止".into())
}

fn display_excerpt(input: &str, max_chars: usize) -> String {
    let mut iter = input.chars().filter(|c| !c.is_control() || *c == '\n');
    let mut s: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        s.push('…');
    }
    s
}

fn decode(stdout: &[u8], stderr: &[u8], success: bool, status: &str) -> Result<Value> {
    let bytes = stdout.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(stdout);
    let parsed: Value = serde_json::from_slice(bytes).map_err(|e| {
        let note = display_excerpt(String::from_utf8_lossy(stderr).trim(), 500);
        format!("CLI 输出不是有效 JSON（退出码 {status}，{e}）。{note}")
    })?;
    match parsed.get("ok").and_then(Value::as_bool) {
        Some(false) => {
            let error = &parsed["error"];
            let code = error["code"].as_str().unwrap_or("unknown");
            let msg = error["message"].as_str().unwrap_or("未提供错误信息");
            let advice = error["advice"].as_str().filter(|s| !s.is_empty());
            let mut result = format!(
                "[{}] {}（退出码 {status}）",
                display_excerpt(code, 80),
                display_excerpt(msg, 800)
            );
            if let Some(advice) = advice {
                result.push('\n');
                result.push_str(&display_excerpt(advice, 500));
            }
            // Show actionable diagnostics only, not arbitrary paths, environment or a full dump.
            for field in ["reason", "lock"] {
                if let Some(value) = error
                    .get("details")
                    .and_then(|d| d.get(field))
                    .and_then(Value::as_str)
                {
                    result.push_str(&format!("\n{field}: {}", display_excerpt(value, 160)));
                }
            }
            Err(result)
        }
        Some(true) if !success => Err(format!(
            "CLI 的 JSON 显示成功，但进程退出码为 {status}；实际状态未确认。"
        )),
        Some(true) => parsed
            .get("data")
            .filter(|data| data.is_object())
            .cloned()
            .ok_or_else(|| "CLI 响应缺少 data 对象，未据此更新界面。".into()),
        None => Err("无法识别 CLI 响应：缺少布尔字段 ok。请确认使用官方管理 CLI。".into()),
    }
}

fn parse_list(data: &Value) -> Result<Vec<Instance>> {
    let raw = data
        .get("instances")
        .and_then(Value::as_array)
        .ok_or("CLI 未返回 data.instances 数组。")?;
    let mut seen = HashSet::new();
    let mut result = Vec::with_capacity(raw.len());
    for (pos, row) in raw.iter().enumerate() {
        let text = |key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| format!("第 {} 项缺少有效的 {key} 字段。", pos + 1))
        };
        let index = row
            .get("index")
            .and_then(Value::as_u64)
            .filter(|i| *i <= u32::MAX as u64)
            .ok_or_else(|| format!("第 {} 项的实例编号无效。", pos + 1))?;
        if !seen.insert(index) {
            return Err(format!("CLI 返回重复的实例编号 {index}；未更新列表。"));
        }
        let optional_bool = |key: &str| -> Result<Option<bool>> {
            row.get(key)
                .map(|v| {
                    v.as_bool()
                        .ok_or_else(|| format!("实例 #{index} 字段 {key} 不是布尔值。"))
                })
                .transpose()
        };
        let optional_str = |key: &str| -> Result<Option<&str>> {
            row.get(key)
                .map(|v| {
                    v.as_str()
                        .ok_or_else(|| format!("实例 #{index} 字段 {key} 不是字符串。"))
                })
                .transpose()
        };
        let name = text("name")?;
        let title = optional_str("title")?
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(name);
        let status = text("status")?;
        let busy = text_allow_empty(row, "busy", index)?;
        result.push(Instance {
            id: index.to_string(),
            name: title.into(),
            status: status.into(),
            running: optional_bool("running")?,
            booted: optional_bool("booted")?,
            engine: optional_str("engine")?
                .filter(|e| !e.is_empty())
                .unwrap_or("classic")
                .into(),
            busy: busy.into(),
            cpu: positive_config(row, "cpu"),
            memory_mb: positive_config(row, "memory_mb"),
            fps: positive_config(row, "fps"),
            resolution: match (
                positive_config(row, "width"),
                positive_config(row, "height"),
            ) {
                (Some(w), Some(h)) => Some(format!("{w} × {h}")),
                _ => positive_config(row, "resolution").map(|p| format!("{p}p")),
            },
        });
    }
    Ok(result)
}

// ModAVDManager v1.0.0 internal/emu/precheck/types.go and
// internal/cli/commands.go (ComponentsStatusResult). Optional add-ons are
// explicitly marked and never counted as missing required components.
fn parse_components(data: &Value) -> Result<Vec<ComponentRow>> {
    let list = data["components"]
        .as_array()
        .ok_or("CLI 未返回 components 数组。")?;
    let mut rows = Vec::with_capacity(list.len());
    for row in list {
        let name = row["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| row["id"].as_str().filter(|s| !s.trim().is_empty()))
            .ok_or("组件缺少名称或标识。")?;
        let present = row["installed"].as_bool().ok_or("组件缺少安装状态。")?;
        let mut detail = Vec::new();
        if let Some(ver) = row["version"].as_str().filter(|s| !s.trim().is_empty()) {
            detail.push(display_excerpt(ver, 80));
        }
        if let Some(build) = row["build"].as_str().filter(|s| !s.trim().is_empty()) {
            detail.push(format!("Build {}", display_excerpt(build, 80)));
        }
        if row["optional"].as_bool() == Some(true) {
            detail.push("可选组件".into());
        }
        if row["local_sdk"].as_bool() == Some(true) {
            detail.push("本地 SDK".into());
        }
        rows.push(ComponentRow {
            name: display_excerpt(name, 160),
            present,
            detail: detail.join(" · "),
        });
    }
    for (key, name) in [("play_store", "Google Play 商店"), ("kernelsu", "KernelSU")] {
        if let Some(addon) = data.get(key).filter(|v| !v.is_null()) {
            // Component availability in this root only; not installed or
            // enabled *inside* an instance, and no installation is performed.
            let present = addon["ready"].as_bool().ok_or("附加组件缺少就绪状态。")?;
            let version = addon["version"].as_str().filter(|s| !s.trim().is_empty());
            rows.push(ComponentRow {
                name: name.into(),
                present,
                detail: version
                    .map(|v| format!("可选资源 · {}", display_excerpt(v, 80)))
                    .unwrap_or_else(|| "可选资源".into()),
            });
        }
    }
    Ok(rows)
}

// internal/usage/usage.go: free_bytes can be null; zero is a legitimate
// allocation. Never coerce absent/invalid byte counts to zero.
fn parse_usage(data: &Value) -> Result<StorageReport> {
    let number = |row: &Value, key: &str| {
        row.get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("CLI 存储报告的 {key} 缺失或不是非负整数。"))
    };
    let list = data["instances"]
        .as_array()
        .ok_or("CLI 存储报告缺少 instances 数组。")?;
    let mut instances = Vec::with_capacity(list.len());
    let mut seen = HashSet::new();
    for row in list {
        let index = number(row, "index")?;
        if index > u32::MAX as u64 || !seen.insert(index) {
            return Err("CLI 存储报告包含无效或重复的实例编号。".into());
        }
        instances.push(InstanceUsage {
            id: index.to_string(),
            total_bytes: number(row, "total_bytes")?,
            data_bytes: number(row, "data_bytes")?,
            overlay_bytes: number(row, "overlay_bytes")?,
            other_bytes: number(row, "other_bytes")?,
        });
    }
    let free = match data.get("free_bytes") {
        None | Some(Value::Null) => None,
        _ => Some(number(data, "free_bytes")?),
    };
    Ok(StorageReport {
        total_bytes: number(data, "total_bytes")?,
        free_bytes: free,
        components_bytes: number(data, "components_bytes")?,
        instances_bytes: number(data, "instances_bytes")?,
        cache_bytes: number(data, "cache_bytes")?,
        logs_bytes: number(data, "logs_bytes")?,
        other_bytes: number(data, "other_bytes")?,
        unreadable: number(data, "unreadable")?,
        skipped_links: number(data, "skipped_links")?,
        instances,
    })
}

fn positive_config(row: &Value, key: &str) -> Option<u32> {
    row.get("config")?
        .get(key)?
        .as_u64()
        .and_then(|i| u32::try_from(i).ok())
        .filter(|i| *i > 0)
}

fn protocol_version(version: &Value) -> Result<String> {
    let seen = version
        .get("protocol")
        .and_then(Value::as_u64)
        .ok_or("CLI version 响应缺少整数 protocol；已停止操作。")?;
    if seen != SUPPORTED_PROTOCOL {
        return Err(format!(
            "此 GUI 支持 CLI 协议 {SUPPORTED_PROTOCOL}，所选 CLI 使用协议 {seen}。未运行实例命令。"
        ));
    }
    version
        .get("version")
        .and_then(Value::as_str)
        .filter(|v| !v.trim().is_empty())
        .map(|v| display_excerpt(v, 100))
        .ok_or_else(|| "CLI version 响应缺少有效版本号；已停止操作。".into())
}

fn text_allow_empty<'a>(row: &'a Value, key: &str, id: u64) -> Result<&'a str> {
    row.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("无法确认实例 #{id} 的 {key} 状态，请使用受支持的官方 CLI。"))
}

fn describe_check(version: &str, protocol: u64, data: &Value) -> Result<String> {
    let ready = data
        .get("ready")
        .and_then(Value::as_bool)
        .ok_or("CLI check 响应缺少 ready 状态")?;
    let items = data
        .get("items")
        .and_then(Value::as_array)
        .ok_or("CLI check 响应缺少 items 列表")?;
    let mut summary = format!(
        "CLI {} · protocol {protocol}\n根目录状态：{}",
        display_excerpt(version, 100),
        if ready {
            "已就绪（不代表全部引擎就绪）"
        } else {
            "未就绪"
        }
    );
    for item in items
        .iter()
        .filter(|i| i.get("ok").and_then(Value::as_bool) != Some(true))
        .take(12)
    {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .or_else(|| item.get("id").and_then(Value::as_str))
            .unwrap_or("未命名检查");
        let detail = item
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("未确认");
        summary.push_str(&format!(
            "\n• {}：{}",
            display_excerpt(title, 100),
            display_excerpt(detail, 300)
        ));
        if let Some(advice) = item
            .get("advice")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            summary.push_str(&format!("；{}", display_excerpt(advice, 300)));
        }
    }
    if let Some(checks) = data.get("engine_checks").and_then(Value::as_array) {
        for e in checks.iter().take(10) {
            let kind = e.get("kind").and_then(Value::as_str).unwrap_or("?");
            let state = match e.get("ready").and_then(Value::as_bool) {
                Some(true) => "已就绪",
                Some(false) => "未就绪",
                None => "未知",
            };
            summary.push_str(&format!("\n{}: {state}", display_excerpt(kind, 60)));
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn list_uses_real_shape_and_rejects_ambiguous_indices() {
        let row = json!({"index":0,"name":"mas_0","title":"测试 01","status":"offline","busy":"","running":false,"booted":false});
        let data = json!({"instances":[row],"ignored_future_key": {"enabled":true}});
        let result = parse_list(&data).expect("list");
        assert_eq!(result[0].id, "0");
        assert_eq!(result[0].name, "测试 01");
        assert_eq!(result[0].engine, "classic");
        assert_eq!(result[0].running, Some(false));
        assert!(parse_list(&json!({"instances":[row,row]})).is_err());
        assert!(parse_list(&json!({"devices":[]})).is_err());
        assert!(parse_list(&json!({"instances":null})).is_err());
        let mut invalid = row.clone();
        invalid["index"] = json!(-1);
        assert!(parse_list(&json!({"instances":[invalid]})).is_err());
        let mut missing = row.clone();
        missing.as_object_mut().unwrap().remove("busy");
        assert!(parse_list(&json!({"instances":[missing]})).is_err());
        let mut future = row;
        future["busy"] = json!("new_lock");
        future["status"] = json!("snapshotting");
        assert_eq!(
            parse_list(&json!({"instances":[future]})).unwrap()[0].busy,
            "new_lock"
        );
    }

    #[test]
    fn reports_validate_the_official_schema_without_making_up_numbers() {
        let items = json!({"components":[{"id":"emu","name":"Emulator","version":"37.3.10",
            "installed": false,"build":"145", "optional":false,"local_sdk":true}],
            "play_store":{"ready":true, "version":"12"}, "kernelsu":{"ready":false, "version":""}});
        let parsed = parse_components(&items).unwrap();
        assert_eq!(parsed.len(), 3);
        assert!(!parsed[0].present);
        assert!(parsed[0].detail.contains("37.3.10"));
        assert!(parsed[1].present && !parsed[2].present);
        assert!(
            parse_components(&json!({"components":[{"name":"SDK","installed":"true"}]})).is_err()
        );
        assert!(parse_components(&json!({"components":null})).is_err());
        let row = json!({"index":2,"total_bytes":1024,"data_bytes":0,"overlay_bytes":1024,"other_bytes":0});
        let mut usage = json!({"total_bytes":5196, "free_bytes":null, "instances_bytes":1024,
            "components_bytes":4096,"cache_bytes":64,"logs_bytes":12, "other_bytes":0,
            "instances":[row],"unreadable":2,"skipped_links":1});
        let parsed = parse_usage(&usage).unwrap();
        assert_eq!(parsed.total_bytes, 5196);
        assert_eq!(parsed.free_bytes, None);
        assert_eq!(parsed.instances[0].overlay_bytes, 1024);
        assert_eq!(parsed.unreadable, 2);
        assert_eq!(parsed.skipped_links, 1);
        usage["free_bytes"] = json!(0);
        assert_eq!(parse_usage(&usage).unwrap().free_bytes, Some(0));
        usage["free_bytes"] = json!(-1);
        assert!(parse_usage(&usage).is_err());
        usage["free_bytes"] = Value::Null;
        usage["instances"] = json!([row, row]);
        assert!(parse_usage(&usage).is_err());
        usage["instances"] = json!([]);
        usage.as_object_mut().unwrap().remove("cache_bytes");
        assert!(parse_usage(&usage).is_err());
    }

    // Captured with the released Linux x64 v1.0.0 binary in an isolated
    // SDK root. components is projected to public fields (no local paths).
    #[test]
    fn real_official_component_and_usage_responses() {
        let c = decode(
            include_bytes!("../tests/fixtures/component-status-linux-v1.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        let rows = parse_components(&c).unwrap();
        assert_eq!(rows.len(), 10);
        assert!(rows.iter().any(|r| r.name.contains("37.1.11")));
        assert!(!rows.iter().any(|r| r.present));
        let u = decode(
            include_bytes!("../tests/fixtures/usage-linux-v1.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        let result = parse_usage(&u).unwrap();
        assert_eq!(
            result.total_bytes,
            result.components_bytes + result.other_bytes
        );
        assert!(result.free_bytes.is_some());
        assert!(result.instances.is_empty());
    }

    #[test]
    fn display_resolution_comes_from_the_cli_not_an_engine_default() {
        let mut row = json!({"index":0,"name":"mas_0","status":"offline","busy":"","config":{}});
        let resolution = |r: &Value| {
            parse_list(&json!({"instances":[r]})).unwrap()[0]
                .resolution
                .clone()
        };
        assert_eq!(resolution(&row), None);
        row["config"] = json!({"width":1920,"height":1080,"resolution":720});
        assert_eq!(resolution(&row).as_deref(), Some("1920 × 1080"));
        row["config"] = json!({"width":0,"height":1080,"resolution":720});
        assert_eq!(resolution(&row).as_deref(), Some("720p"));
    }

    #[test]
    fn strict_envelope_and_error_advice() {
        let fail=br#"{"ok":false,"error":{"code":"busy","message":"in use","advice":"try later"},"data":{"index":1}}"#;
        let msg = decode(fail, b"", false, "5").unwrap_err();
        assert!(msg.contains("busy") && msg.contains("try later"));
        assert!(decode(fail, b"", true, "0").is_err());
        assert!(decode(br#"{"ok":true,"data":{}}"#, b"", false, "1").is_err());
        assert!(decode(br#"{"ok":true}"#, b"", true, "0").is_err());
        assert!(decode(br#"{"data":{"instances":[]}}"#, b"", true, "0").is_err());
        assert!(
            decode(b"text", b"wrong version", false, "1")
                .unwrap_err()
                .contains("wrong version")
        );
        assert_eq!(
            decode(br#"{"ok":true,"data":{"n":0}}"#, b"logs", true, "0").unwrap()["n"],
            0
        );
    }

    #[test]
    fn actions_use_strict_indices_and_an_indivisible_title() {
        let argv = Operation::Rename {
            id: "0",
            title: "--yes & \"P Q\"; 别名",
        }
        .args()
        .unwrap();
        assert_eq!(
            argv,
            ["set", "0", "--title=--yes & \"P Q\"; 别名"].map(OsString::from)
        );
        assert_eq!(
            Operation::Create("").args().unwrap(),
            if cfg!(windows) {
                vec!["create", "--engine", "next"]
            } else {
                vec!["create"]
            }
            .into_iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
        );
        for bad in ["", "-1", "01", "1 --all", "+1", "all"] {
            assert!(Operation::Stop(bad).args().is_err());
        }
        assert!(
            Operation::Rename {
                id: "1",
                title: "  "
            }
            .args()
            .is_err()
        );
        assert!(Operation::Create("abc\0def").args().is_err());
    }

    #[test]
    fn handshake_rejects_wrong_or_underspecified_protocols() {
        for data in [
            json!({"version":"1","protocol":"2"}),
            json!({"version":"1","protocol":3}),
            json!({"version":"","protocol":2}),
            json!({"protocol":2}),
            json!({"version":"1"}),
        ] {
            assert!(protocol_version(&data).is_err());
        }
        assert_eq!(
            protocol_version(
                &serde_json::from_str::<Value>(include_str!("../tests/fixtures/version.json"))
                    .unwrap()["data"]
            )
            .unwrap(),
            "1.0.0"
        );
    }

    #[test]
    fn captured_cli_protocol_fixtures() {
        let list = decode(
            include_bytes!("../tests/fixtures/list-empty.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        assert!(parse_list(&list).unwrap().is_empty());
        let mixed = decode(
            include_bytes!("../tests/fixtures/list-mixed.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        let rows = parse_list(&mixed).unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].cpu, Some(4));
        assert_eq!(rows[3].status, "create_failed");
        assert!(!rows[4].busy.is_empty());
        let offline = decode(
            include_bytes!("../tests/fixtures/list-offline.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        assert_eq!(parse_list(&offline).unwrap()[0].running, Some(false));
        let busy = decode(
            include_bytes!("../tests/fixtures/busy.json"),
            b"",
            false,
            "5",
        )
        .unwrap_err();
        assert!(busy.contains("reason: locked") && busy.contains("lock: config"));
        let check = decode(
            include_bytes!("../tests/fixtures/check-not-ready.json"),
            b"",
            true,
            "0",
        )
        .unwrap();
        assert!(
            describe_check("1.0.0", 2, &check)
                .unwrap()
                .contains("未就绪")
        );
        assert!(
            decode(
                include_bytes!("../tests/fixtures/not-found.json"),
                b"",
                false,
                "3"
            )
            .is_err()
        );
    }

    #[test]
    fn bounded_output_is_drained_not_trusted_when_truncated() {
        let cap = capture(drain(io::Cursor::new(vec![b'x'; 75_000]), 17)).unwrap();
        assert_eq!(cap.bytes.len(), 17);
        assert!(cap.truncated);
        assert!(
            !capture(drain(io::Cursor::new(vec![b'y'; 3]), 3))
                .unwrap()
                .truncated
        );
    }

    #[test]
    fn check_success_is_not_the_same_as_host_readiness() {
        let data = json!({"ready":false,"items":[{"ok":false,"id":"disk","title":"Disk","reason":"too small","advice":"free space"}],
                        "engine_checks":[{"kind":"next","ready":false}]});
        let msg = describe_check("1.0.0", 2, &data).unwrap();
        assert!(msg.contains("未就绪") && msg.contains("too small") && msg.contains("free space"));
        assert!(describe_check("1.0.0", 2, &json!({})).is_err());
    }

    /// Native fake CLI, compiled using the same toolchain as the test. This
    /// exercises Windows process quoting too; it does not need ModAVD, an SDK,
    /// WHPX, network, a shell or admin rights.
    #[test]
    fn subprocess_adapter_round_trip_in_root_with_spaces() {
        struct Tmp(PathBuf);
        impl Drop for Tmp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = Tmp(std::env::temp_dir().join(format!(
            "modavd rust fixture {} {nonce}",
            std::process::id()
        )));
        let root = tmp.0.join("Mock SDK");
        let tools = root.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::create_dir(root.join("sdk")).unwrap();
        let executable = tools.join(CLI_FILE);
        let source = tmp.0.join("fake.rs");
        let fake = r###"
use std::{env,fs,process};
fn main(){
    let args:Vec<String>=env::args().skip(1).collect();
    assert_eq!(args[0], "--root");
    let root = std::path::Path::new(&args[1]);
    assert!(root.is_absolute());
    // macOS may expose the selected path as /var/... while getcwd
    // returns /private/var/.... Compare directory identity, not spelling.
    assert_eq!(root.canonicalize().unwrap(), env::current_dir().unwrap().canonicalize().unwrap());
    assert_eq!(args[2],"--json");
    fs::write("last-argv.txt",args[3..].join("\n")).unwrap();
    eprintln!("diagnostics on stderr");
    let reply=match args[3].as_str(){
        "version" if std::path::Path::new("future-protocol").exists()=>r#"{"ok":true,"data":{"version":"future","protocol":99}}"#,
        "version"=>r#"{"ok":true,"data":{"version":"1.0.0","protocol":2}}"#,
        "check"=>r#"{"ok":true,"data":{"ready":false,"items":[]}}"#,
        "components" if args[4]=="status"=>r#"{"ok":true,"data":{"components":[]}}"#,
        "usage"=>r#"{"ok":true,"data":{"total_bytes":0,"free_bytes":null,"instances_bytes":0,"components_bytes":0,"cache_bytes":0,"logs_bytes":0,"other_bytes":0,"instances":[],"unreadable":0,"skipped_links":0}}"#,
        "list"=>r#"{"ok":true,"data":{"instances":[{"index":3,"name":"mas_3","title":"A B","status":"offline","running":false,"booted":false,"busy":""}]}}"#,
        "set"|"start"=>r#"{"ok":true,"data":{"instance":{"index":3}}}"#,
        "clone"=>r#"{"ok":true,"data":{"source":3,"instance":{"index":4}}}"#,
        "stop"=>{println!(r#"{{"ok":false,"error":{{"code":"busy","message":"active","advice":"retry later"}}}}"#);process::exit(5)},
        "create"=>r#"{"ok":true,"data":{"index":3}}"#,
        _=>process::exit(2)
    };
    println!("{reply}");
}
"###;
        std::fs::write(&source, fake).unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let status = Command::new(rustc)
            .arg("--edition=2021")
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .status()
            .unwrap();
        assert!(status.success(), "failed to compile native fixture");
        assert!(Cli::new(PathBuf::from(".")).is_err());
        let cli = Cli::discover(Some(&root)).unwrap();
        assert_eq!(cli.path(), executable);
        assert_eq!(cli.root(), root);
        assert_eq!(Cli::new(executable.clone()).unwrap().root(), root);
        // Explicit paths may not select the upstream GUI, even on a
        // case-insensitive macOS volume.
        let graphical = root.join("ModAVD.app/Contents/MacOS/ModAVD");
        std::fs::create_dir_all(graphical.parent().unwrap()).unwrap();
        std::fs::copy(&executable, &graphical).unwrap();
        assert!(Cli::new(graphical).is_err());
        let standalone = tmp.0.join("Standalone 零");
        let standalone_dir = if cfg!(target_os = "linux") {
            standalone.clone()
        } else {
            standalone.join("tools")
        };
        std::fs::create_dir_all(&standalone_dir).unwrap();
        let separate_exe = standalone_dir.join(CLI_FILE);
        std::fs::copy(&executable, &separate_exe).unwrap();
        let separate = Cli::with_root(&separate_exe, &root).unwrap();
        assert_eq!(separate.verify_protocol().unwrap(), "1.0.0");
        assert!(Cli::with_root(&separate_exe, &standalone).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&separate_exe, std::fs::Permissions::from_mode(0o644))
                .unwrap();
            assert!(
                Cli::with_root(&separate_exe, &root)
                    .unwrap_err()
                    .contains("可执行权限")
            );
        }
        let args = || std::fs::read_to_string(root.join("last-argv.txt")).unwrap();
        assert_eq!(cli.list().unwrap()[0].name, "A B");
        assert!(cli.components().unwrap().is_empty());
        assert_eq!(args(), "components\nstatus");
        assert_eq!(cli.usage().unwrap().free_bytes, None);
        assert_eq!(args(), "usage");
        cli.start_with_window("3", true).unwrap();
        assert_eq!(args(), "start\n3\n--window");
        cli.start_with_window("3", false).unwrap();
        assert_eq!(args(), "start\n3\n--headless");
        assert!(cli.stop("3").unwrap_err().contains("retry later"));
        assert_eq!(args(), "stop\n3");
        cli.rename("3", "M & \"Q Q\" | 猫").unwrap();
        assert_eq!(args(), "set\n3\n--title=M & \"Q Q\" | 猫");
        cli.create("").unwrap();
        assert_eq!(
            args(),
            if cfg!(windows) {
                "create\n--engine\nnext"
            } else {
                "create"
            }
        );
        cli.clone_instance("3", "Twin").unwrap();
        assert_eq!(args(), "clone\n3\n--title=Twin");
        assert!(cli.diagnose().unwrap().contains("未就绪"));
        assert!(cli.stop("--all").is_err());
        assert_eq!(args(), "check");
        std::fs::write(root.join("future-protocol"), "").unwrap();
        assert!(cli.components().unwrap_err().contains("99"));
        assert_eq!(args(), "version");
        assert!(cli.usage().unwrap_err().contains("99"));
        assert_eq!(args(), "version");
        assert!(cli.stop("3").unwrap_err().contains("99"));
        assert_eq!(
            args(),
            "version",
            "an incompatible CLI must receive no stop command"
        );
    }
}
