#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod backend;
mod explorer;
mod fluent;
use backend::{Cli, ComponentRow, Instance, StorageReport};
use eframe::egui::{
    self, Align, Align2, Button, Color32, FontId, Frame, Layout, Margin, RichText, Sense, Stroke,
    Ui, Vec2, pos2, vec2,
};
use explorer::{ExplorerIndex, GalleryLayout, SortOrder};
use fluent::{action, eyebrow, note, subline};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

const CORAL: Color32 = Color32::from_rgb(240, 112, 96);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy)]
struct Palette {
    chrome: Color32,
    canvas: Color32,
    surface: Color32,
    hover: Color32,
    selected: Color32,
    line: Color32,
    ink: Color32,
    muted: Color32,
    accent: Color32,
    running: Color32,
    amber: Color32,
    danger: Color32,
}
impl Palette {
    fn new(dark: bool) -> Self {
        let g = Color32::from_gray;
        if dark {
            Self {
                chrome: g(31),
                canvas: g(37),
                surface: g(43),
                hover: g(52),
                selected: g(58),
                line: g(66),
                ink: g(242),
                muted: g(174),
                accent: Color32::from_rgb(245, 138, 123),
                running: Color32::from_rgb(113, 205, 146),
                amber: Color32::from_rgb(241, 189, 115),
                danger: Color32::from_rgb(255, 150, 143),
            }
        } else {
            Self {
                chrome: g(243),
                canvas: g(249),
                surface: Color32::WHITE,
                hover: g(239),
                selected: g(232),
                line: g(222),
                ink: g(27),
                muted: g(96),
                accent: Color32::from_rgb(178, 64, 46),
                running: Color32::from_rgb(19, 123, 65),
                amber: Color32::from_rgb(151, 87, 21),
                danger: Color32::from_rgb(163, 38, 34),
            }
        }
    }
    fn ui(ui: &Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    En,
    Zh,
}
impl Lang {
    fn t(self, en: &'static str, zh: &'static str) -> &'static str {
        if self == Self::Zh { zh } else { en }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: String,
    name: String,
    status: String,
    running: Option<bool>,
    busy: String,
    engine: String,
    booted: Option<bool>,
    cpu: Option<u32>,
    memory_mb: Option<u32>,
    fps: Option<u32>,
    resolution: Option<String>,
}
impl From<Instance> for Row {
    fn from(x: Instance) -> Self {
        Self {
            id: x.id,
            name: x.name,
            status: x.status,
            running: x.running,
            busy: x.busy,
            engine: x.engine,
            booted: x.booted,
            cpu: x.cpu,
            memory_mb: x.memory_mb,
            fps: x.fps,
            resolution: x.resolution,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Offline,
    Online,
    Busy,
    Unknown,
}
impl Row {
    fn state(&self) -> State {
        if !self.busy.is_empty() {
            return State::Busy;
        }
        match (self.status.as_str(), self.running) {
            ("offline", Some(false)) => State::Offline,
            ("online", Some(true)) => State::Online,
            ("starting" | "stopping" | "creating" | "bridging", _) => State::Busy,
            _ => State::Unknown,
        }
    }
}
impl State {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Offline => l.t("Offline", "已关机"),
            Self::Online => l.t("Online", "运行中"),
            Self::Busy => l.t("Busy", "处理中"),
            Self::Unknown => l.t("Unknown", "状态未定"),
        }
    }
    fn color(self, p: Palette) -> Color32 {
        match self {
            Self::Offline => p.muted,
            Self::Online => p.running,
            Self::Busy => p.amber,
            Self::Unknown => p.danger,
        }
    }
}
#[cfg(test)]
fn test_rows() -> Vec<Row> {
    [
        ("0", "Daily driver", "next", "online", Some(true), ""),
        ("1", "Release candidate", "next", "offline", Some(false), ""),
        (
            "2",
            "Compatibility lab",
            "classic",
            "offline",
            Some(false),
            "",
        ),
        ("3", "Play sandbox", "next", "offline", Some(false), ""),
    ]
    .into_iter()
    .map(|(id, name, engine, status, running, busy)| Row {
        id: id.into(),
        name: name.into(),
        engine: engine.into(),
        status: status.into(),
        running,
        busy: busy.into(),
        booted: running,
        cpu: Some(4),
        memory_mb: Some(4096),
        fps: Some(60),
        resolution: Some("1920 × 1080".to_owned()),
    })
    .collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Start,
    Stop,
    Create,
    Rename,
    Clone,
}
impl Op {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Start => l.t("Start", "启动"),
            Self::Stop => l.t("Stop", "停止"),
            Self::Create => l.t("New instance", "新建实例"),
            Self::Rename => l.t("Rename", "重命名"),
            Self::Clone => l.t("Clone", "克隆"),
        }
    }
    fn allowed(self, s: State) -> bool {
        match self {
            Self::Start | Self::Rename | Self::Clone => s == State::Offline,
            Self::Stop => s == State::Online,
            Self::Create => true,
        }
    }
}
#[derive(Default)]
struct Options {
    path: Option<PathBuf>,
    executable: Option<PathBuf>,
    lang: Option<Lang>,
}
fn args() -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = std::env::args_os().skip(1);
    while let Some(raw) = it.next() {
        match raw.to_str() {
            Some("--root") => {
                o.path = Some(
                    it.next()
                        .filter(|v| !v.is_empty())
                        .ok_or("Expected an installation directory after --root")?
                        .into(),
                )
            }
            Some("--cli") => {
                o.executable = Some(
                    it.next()
                        .filter(|v| !v.is_empty())
                        .ok_or("Expected an executable after --cli")?
                        .into(),
                )
            }
            Some("--lang") => {
                o.lang = Some(
                    match it.next().and_then(|v| v.into_string().ok()).as_deref() {
                        Some("zh" | "zh-CN") => Lang::Zh,
                        Some("en") => Lang::En,
                        _ => return Err("Expected --lang zh or --lang en".into()),
                    },
                )
            }
            Some("--help" | "-h") => {
                println!("ModAVD Rust Manager [--root DIRECTORY] [--cli FILE] [--lang en|zh]");
                std::process::exit(0)
            }
            _ => return Err(format!("Unrecognized option: {}", raw.to_string_lossy())),
        }
    }
    Ok(o)
}
fn configure(ctx: &egui::Context) -> bool {
    #[cfg(windows)]
    let files = {
        let windows = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        [
            windows.join("Fonts/msyh.ttc"),
            windows.join("Fonts/simsun.ttc"),
        ]
    };
    #[cfg(target_os = "macos")]
    let files = [
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
    ];
    #[cfg(not(any(windows, target_os = "macos")))]
    let files = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-ttc-fonts/NotoSansCJK-Regular.ttc",
    ];
    for file in files {
        if let Ok(bytes) = std::fs::read(file) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "system-cjk".into(),
                egui::FontData::from_owned(bytes).into(),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .push("system-cjk".into());
            }
            ctx.set_fonts(fonts);
            return true;
        }
    }
    false
}
type RowsResult = Result<Vec<Row>, String>;
fn inventory(c: &Cli) -> RowsResult {
    c.list()
        .map(|items| items.into_iter().map(Row::from).collect())
}
#[derive(Clone)]
struct Mutation {
    op: Op,
    target: Option<Row>,
    value: String,
    window: bool,
}
impl Mutation {
    fn execute(&self, c: &Cli) -> Result<String, String> {
        if self.op == Op::Create {
            return c.create(self.value.trim());
        }
        let row = self.target.as_ref().ok_or("Missing target")?;
        let now = inventory(c)?
            .into_iter()
            .find(|r| r.id == row.id)
            .ok_or("The target no longer exists. Refresh and try again.")?;
        if now.name != row.name || now.engine != row.engine || !self.op.allowed(now.state()) {
            return Err(
                "Instance changed since selection. Refresh the list before trying again.".into(),
            );
        }
        match self.op {
            Op::Start => c.start_with_window(&row.id, self.window),
            Op::Stop => c.stop(&row.id),
            Op::Rename => c.rename(&row.id, self.value.trim()),
            Op::Clone => c.clone_instance(&row.id, self.value.trim()),
            Op::Create => unreachable!(),
        }
    }
}
enum Event {
    Connected(Result<(Cli, String, RowsResult), String>),
    Diagnosed(Result<String, String>),
    Components(Result<Vec<ComponentRow>, String>),
    Storage(Result<StorageReport, String>),
    Refreshed(RowsResult),
    Mutated(Result<String, String>, RowsResult),
    Picked(ConnectionField, Option<PathBuf>),
}
#[derive(Clone, Copy)]
enum ConnectionField {
    Root,
    Cli,
}

fn connection_path(input: &str) -> Option<PathBuf> {
    let input = input.trim();
    (!input.is_empty()).then(|| PathBuf::from(input))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Instances,
    Components,
    Storage,
    Activity,
    Diagnostics,
    Settings,
}
impl View {
    const ALL: [Self; 6] = [
        Self::Instances,
        Self::Components,
        Self::Storage,
        Self::Activity,
        Self::Diagnostics,
        Self::Settings,
    ];
    fn labels(self, l: Lang) -> &'static str {
        match self {
            Self::Instances => l.t("Emulators", "模拟器"),
            Self::Components => l.t("Engine components", "引擎组件"),
            Self::Storage => l.t("Storage space", "存储空间"),
            Self::Activity => l.t("Task center", "任务中心"),
            Self::Diagnostics => l.t("Diagnostics & logs", "诊断与日志"),
            Self::Settings => l.t("Settings", "设置"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Online,
    Offline,
}
struct Dialog {
    op: Op,
    target: Option<Row>,
    input: String,
}
impl Dialog {
    fn valid(&self) -> bool {
        match self.op {
            Op::Rename => {
                !self.input.trim().is_empty()
                    && self
                        .target
                        .as_ref()
                        .is_some_and(|t| self.input.trim() != t.name)
            }
            _ => true,
        }
    }
}
struct Entry {
    seq: u64,
    time: String,
    msg: String,
    err: bool,
}
struct App {
    lang: Lang,
    cjk: bool,
    cli: Option<Cli>,
    rows: Vec<Row>,
    selected: Option<String>,
    view: View,
    filter: Filter,
    search: String,
    windowed: bool,
    logs: VecDeque<Entry>,
    seq: u64,
    rx: Receiver<Event>,
    tx: Sender<Event>,
    job: Option<String>,
    stale: bool,
    error: Option<String>,
    open_connection: bool,
    index: ExplorerIndex,
    sort: SortOrder,
    gallery: bool,
    inspector: bool,
    gallery_inspector: bool,
    rail_expanded: bool,
    rail_overlay: bool,
    detail_overlay: bool,
    theme: ThemeChoice,
    previous_dark: Option<bool>,
    diagnostics: Option<Result<String, String>>,
    components: Option<Result<Vec<ComponentRow>, String>>,
    storage: Option<Result<StorageReport, String>>,
    path_input: String,
    cli_input: String,
    picking: bool,
    dialog: Option<Dialog>,
    updated: Option<Instant>,
    auto_refresh: bool,
    mutation_pending: bool,
    close_blocked: bool,
    started: Instant,
    op_status: Option<String>,
}
impl App {
    fn new(ctx: &egui::Context, o: Options) -> Self {
        let mut app = Self::unconnected(ctx, &o);
        app.connect(ctx, o.path, o.executable);
        app
    }
    fn unconnected(ctx: &egui::Context, o: &Options) -> Self {
        let cjk = configure(ctx);
        let lang = if cjk {
            o.lang
                .unwrap_or(if cfg!(windows) { Lang::Zh } else { Lang::En })
        } else {
            Lang::En
        };
        let (tx, rx) = mpsc::channel();
        Self {
            lang,
            cjk,
            cli: None,
            rows: vec![],
            selected: None,
            view: View::Instances,
            filter: Filter::All,
            search: String::new(),
            windowed: true,
            logs: VecDeque::new(),
            seq: 0,
            rx,
            tx,
            job: None,
            stale: false,
            error: None,
            open_connection: false,
            index: ExplorerIndex::default(),
            sort: SortOrder::default(),
            gallery: false,
            inspector: true,
            gallery_inspector: false,
            rail_expanded: true,
            rail_overlay: false,
            detail_overlay: false,
            theme: ThemeChoice::System,
            previous_dark: None,
            diagnostics: None,
            components: None,
            storage: None,
            path_input: o
                .path
                .as_ref()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            cli_input: o
                .executable
                .as_ref()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            picking: false,
            dialog: None,
            updated: None,
            auto_refresh: false,
            mutation_pending: false,
            close_blocked: false,
            started: Instant::now(),
            op_status: None,
        }
    }
    fn log(&mut self, s: impl Into<String>, err: bool) {
        self.seq += 1;
        let seconds = self.started.elapsed().as_secs();
        self.logs.push_front(Entry {
            seq: self.seq,
            time: format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                (seconds / 60) % 60,
                seconds % 60
            ),
            msg: s.into().chars().take(6000).collect(),
            err,
        });
        self.logs.truncate(150);
    }
    fn set_rows(&mut self, mut rows: Vec<Row>) {
        rows.sort_by_key(|r| r.id.parse::<u64>().unwrap_or(u64::MAX));
        self.rows = rows;
        self.index.invalidate();
        if !self
            .rows
            .iter()
            .any(|r| Some(&r.id) == self.selected.as_ref())
        {
            self.selected = self.rows.first().map(|r| r.id.clone());
        }
        self.updated = Some(Instant::now());
        self.stale = false;
    }
    fn launch<F>(&mut self, ctx: &egui::Context, name: &str, f: F)
    where
        F: FnOnce() -> Event + Send + 'static,
    {
        let tx = self.tx.clone();
        let cx = ctx.clone();
        self.job = Some(name.into());
        self.op_status = None;
        thread::spawn(move || {
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
                    Event::Refreshed(Err(
                        "The worker terminated unexpectedly. Refresh or reconnect.".into(),
                    ))
                });
            let _ = tx.send(result);
            cx.request_repaint();
        });
    }
    fn connect(&mut self, ctx: &egui::Context, path: Option<PathBuf>, executable: Option<PathBuf>) {
        if self.job.is_some() {
            return;
        }
        let label = self.lang.t("Connecting", "正在连接");
        self.cli = None;
        self.rows.clear();
        self.index.invalidate();
        self.diagnostics = None;
        self.components = None;
        self.storage = None;
        self.selected = None;
        self.error = None;
        self.stale = true;
        self.auto_refresh = false;
        self.dialog = None;
        self.launch(ctx, label, move || {
            let detected = match (path.as_deref(), executable.as_deref()) {
                (Some(root), Some(exe)) => Cli::with_root(exe, root),
                (r, e) => Cli::discover(r.or(e)),
            };
            Event::Connected(detected.and_then(|c| {
                let version = c.verify_protocol()?;
                let rows = inventory(&c);
                Ok((c, version, rows))
            }))
        });
    }
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.job.is_some() {
            return;
        }
        if let Some(c) = self.cli.clone() {
            self.launch(ctx, self.lang.t("Refreshing", "正在刷新"), move || {
                Event::Refreshed(inventory(&c))
            })
        }
    }
    fn mutate(&mut self, ctx: &egui::Context, m: Mutation) {
        if !self.can_write() {
            return;
        }
        let Some(c) = self.cli.clone() else { return };
        let name = m.op.label(self.lang);
        self.log(
            format!(
                "{} · {}",
                name,
                m.target
                    .as_ref()
                    .map(|r| r.name.as_str())
                    .unwrap_or(m.value.as_str())
            ),
            false,
        );
        self.mutation_pending = true;
        self.close_blocked = false;
        self.launch(ctx, name, move || {
            let outcome = m.execute(&c);
            Event::Mutated(outcome, inventory(&c))
        });
    }
    fn can_write(&self) -> bool {
        self.cli.is_some() && !self.stale && self.job.is_none()
    }
    fn fault(&mut self, reason: String) {
        self.error = Some(reason.clone());
        self.log(reason, true);
    }
    fn picked(&mut self, ctx: &egui::Context, field: ConnectionField) {
        if self.picking {
            return;
        }
        self.picking = true;
        let tx = self.tx.clone();
        let cx = ctx.clone();
        thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let p = match field {
                ConnectionField::Root => dialog.pick_folder(),
                ConnectionField::Cli => dialog.pick_file(),
            };
            let _ = tx.send(Event::Picked(field, p));
            cx.request_repaint();
        });
    }
    fn receive(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Diagnosed(result) => {
                    self.job = None;
                    if let Err(e) = &result {
                        self.log(e.clone(), true);
                    }
                    self.diagnostics = Some(result);
                }
                Event::Components(result) => {
                    self.job = None;
                    if let Err(e) = &result {
                        self.log(e.clone(), true);
                    }
                    self.components = Some(result);
                }
                Event::Storage(result) => {
                    self.job = None;
                    if let Err(e) = &result {
                        self.log(e.clone(), true);
                    }
                    self.storage = Some(result);
                }
                Event::Picked(field, p) => {
                    self.picking = false;
                    if let Some(p) = p {
                        let target = match field {
                            ConnectionField::Root => &mut self.path_input,
                            ConnectionField::Cli => &mut self.cli_input,
                        };
                        *target = p.to_string_lossy().into_owned();
                    }
                }
                Event::Connected(result) => {
                    self.job = None;
                    match result {
                        Ok((cli, version, rows)) => {
                            self.error = None;
                            self.log(
                                format!(
                                    "{} · CLI {} / protocol 2 · {}",
                                    self.lang.t("Connected", "已连接"),
                                    version,
                                    cli.root().display()
                                ),
                                false,
                            );
                            self.cli = Some(cli);
                            match rows {
                                Ok(rows) => self.set_rows(rows),
                                Err(e) => {
                                    self.stale = true;
                                    self.fault(e);
                                }
                            }
                        }
                        Err(e) => {
                            self.cli = None;
                            self.fault(e);
                        }
                    }
                }
                Event::Refreshed(res) => {
                    self.mutation_pending = false;
                    self.close_blocked = false;
                    self.job = None;
                    match res {
                        Ok(rows) => {
                            self.error = None;
                            self.set_rows(rows);
                        }
                        Err(e) => {
                            self.stale = true;
                            self.auto_refresh = false;
                            self.fault(e);
                        }
                    }
                }
                Event::Mutated(res, rows) => {
                    self.mutation_pending = false;
                    self.close_blocked = false;
                    self.job = None;
                    self.error = None;
                    match res {
                        Ok(v) => {
                            let note = if v.trim().is_empty() {
                                self.lang.t("Operation completed.", "操作已完成。").into()
                            } else {
                                v
                            };
                            self.log(note.clone(), false);
                            self.op_status = Some(note.chars().take(240).collect());
                        }
                        Err(e) => self.fault(e),
                    }
                    match rows {
                        Ok(rows) => self.set_rows(rows),
                        Err(e) => {
                            self.stale = true;
                            self.auto_refresh = false;
                            let msg =
                                format!("{}: {}", self.lang.t("Refresh failed", "刷新失败"), e);
                            self.fault(msg);
                        }
                    }
                }
            }
        }
    }
    fn pick_op(&mut self, op: Op, target: Option<Row>) {
        if !self.can_write() {
            return;
        }
        let input = match (op, target.as_ref()) {
            (Op::Rename, Some(r)) => r.name.clone(),
            _ => String::new(),
        };
        self.dialog = Some(Dialog { op, target, input });
    }
}
// FLUENT_LAYOUT
impl App {
    fn dialogs(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        if self.open_connection {
            let mut accept = false;
            let mut close = false;
            let result = egui::Modal::new(egui::Id::new("connection")).show(ctx, |ui| {
                ui.set_width(435.);
                eyebrow(ui, "MODAVD   /   CLI");
                ui.heading(l.t("Connect an installation", "连接安装目录"));
                note(ui, l.t(
                    "Choose the existing ModAVD root containing sdk/ or mas-avd.json. Nothing is downloaded.",
                    "选择已有的 ModAVD 安装根目录（内含 sdk/ 或 mas-avd.json）。不会下载任何文件。",
                ));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.picking, Button::new(l.t("Browse folder…", "浏览目录…"))).clicked() {
                        self.picked(ctx, ConnectionField::Root);
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(f32::INFINITY)
                        .hint_text(l.t("Installation root", "安装根目录")));
                });
                ui.add_space(8.);
                note(ui, l.t(
                    "If the official CLI is installed separately, select its executable as well. Leave this empty to use the CLI in the installation.",
                    "只有在官方 CLI 独立安装时才需要选择其可执行文件。留空则使用安装目录中的 CLI。",
                ));
                let cli_hint = if cfg!(windows) { "tools/modavd.exe" }
                    else if cfg!(target_os = "macos") { "tools/modavd" }
                    else { "modavd" };
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.picking, Button::new(l.t("Browse CLI…", "浏览 CLI…"))).clicked() {
                        self.picked(ctx, ConnectionField::Cli);
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.cli_input).desired_width(f32::INFINITY).hint_text(cli_hint));
                });
                if let Some(cli) = self.cli.as_ref() {
                    subline(ui, "CLI", &cli.path().display().to_string());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let ready = !self.picking && self.job.is_none()
                        && (!self.path_input.trim().is_empty() || !self.cli_input.trim().is_empty());
                    if action(ui, l.t("Connect", "连接"), ready, true).clicked() { accept = true; }
                    if action(ui, l.t("Cancel", "取消"), !self.picking, false).clicked() { close = true; }
                });
            });
            if accept {
                self.open_connection = false;
                self.connect(
                    ctx,
                    connection_path(&self.path_input),
                    connection_path(&self.cli_input),
                );
            } else if !self.picking && (close || result.should_close()) {
                self.open_connection = false;
            }
            return;
        }
        let Some(mut d) = self.dialog.take() else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        let result=egui::Modal::new(egui::Id::new("mutation-confirm")).show(ctx,|ui|{
            ui.set_width(415.);eyebrow(ui,l.t("INSTANCE ACTION","实例操作"));ui.heading(d.op.label(l));
            if let Some(row)=d.target.as_ref(){subline(ui,l.t("Target","目标"),&format!("{}  ·  #{}",row.name,row.id));}
            let prompt= match d.op {
                Op::Start=>if self.windowed{l.t("Start the instance with its own window. Initial setup may take several minutes.","在独立窗口启动该实例。首次准备可能需要几分钟。")}else{l.t("Start without an emulator window. Stop before switching display modes.","无窗口启动。要切换显示方式，请先停止实例。")},
                Op::Stop=>l.t("Request a normal shutdown. Any active applications in this guest will stop.","请求正常关机。此实例内运行的应用也会停止。"),
                Op::Create=>l.t("Create a new instance in this installation. Leave the title blank for the CLI default; initial setup can take several minutes.","在当前安装目录创建新实例。名称可留空，使用 CLI 默认值；初始化可能需要几分钟。"),
                Op::Clone=>l.t("Copy the stopped instance, including apps, accounts and local data. The copy will use additional disk space. Title is optional.","完整复制已关机的实例，包括应用、账号与本地数据。副本会占用额外空间，名称可留空。"),
                Op::Rename=>l.t("Change the display name, not the instance index or data.","仅更改显示名称；实例编号和数据不变。"),
            };
            ui.label(RichText::new(prompt));
            if matches!(d.op,Op::Create|Op::Clone|Op::Rename){
                let hint=l.t("Display name","显示名称");
                ui.add(egui::TextEdit::singleline(&mut d.input).desired_width(f32::INFINITY).hint_text(hint));
            }
            ui.separator();ui.horizontal(|ui|{
                let ready=d.valid()&&self.can_write();
                if action(ui,d.op.label(l),ready,true).clicked(){accept=true;}
                if action(ui,l.t("Cancel","取消"),true,false).clicked(){cancel=true;}
            });
        });
        if accept && d.valid() {
            self.mutate(
                ctx,
                Mutation {
                    op: d.op,
                    target: d.target,
                    value: d.input,
                    window: self.windowed,
                },
            );
        } else if !cancel && !result.should_close() {
            self.dialog = Some(d);
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.workspace(ctx);
    }
}
fn main() -> eframe::Result<()> {
    let o = match args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2)
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(1144., 702.))
            .with_min_inner_size(Vec2::new(480., 500.))
            .with_decorations(false)
            .with_title("ModAVD Rust Manager"),
        ..Default::default()
    };
    eframe::run_native(
        "ModAVD Rust Manager",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, o)))),
    )
}
#[cfg(test)]
mod ui_tests {
    use super::*;
    #[test]
    fn unknown_and_transition_refuse_commands() {
        let mut row = test_rows().remove(1);
        assert!(Op::Start.allowed(row.state()));
        row.busy = "maintenance".into();
        assert_eq!(row.state(), State::Busy);
        for op in [Op::Start, Op::Stop, Op::Clone, Op::Rename] {
            assert!(!op.allowed(row.state()));
        }
        row.busy.clear();
        row.running = Some(true);
        assert_eq!(row.state(), State::Unknown);
        row.status = "online".into();
        assert!(Op::Stop.allowed(row.state()));
        assert!(!Op::Start.allowed(row.state()));
        row.running = None;
        assert_eq!(row.state(), State::Unknown);
    }
    #[test]
    fn rename_requires_a_new_nonempty_name() {
        let row = test_rows().remove(2);
        let mut d = Dialog {
            op: Op::Rename,
            target: Some(row.clone()),
            input: String::new(),
        };
        for wrong in ["", "   ", &row.name] {
            d.input = wrong.into();
            assert!(!d.valid());
        }
        d.input = "Other title".into();
        assert!(d.valid());
    }
    fn frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1100., 780.),
            )),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            if app.cli.is_none() && !app.rows.is_empty() {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if app.view == View::Activity {
                        app.activity(ui);
                    } else {
                        app.instances(ui, ctx);
                    }
                });
            } else {
                app.workspace(ctx);
            }
        })
    }
    fn text_center(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    if t.galley.job.text == text && t.visual_bounding_rect().intersects(s.clip_rect)
                    {
                        return Some(t.visual_bounding_rect().center());
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("missing visible text: {text}"))
    }
    fn click(ctx: &egui::Context, app: &mut App, pos: egui::Pos2) {
        for down in [true, false] {
            let _ = frame(
                ctx,
                app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: down,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }
    #[test]
    fn actual_inventory_selection_and_disconnected_mutation_gate() {
        let ctx = egui::Context::default();
        let mut app = App::unconnected(
            &ctx,
            &Options {
                lang: Some(Lang::En),
                ..Default::default()
            },
        );
        app.job = None;
        app.set_rows(test_rows());
        let _ = frame(&ctx, &mut app, vec![]);
        let first = frame(&ctx, &mut app, vec![]);
        let row = text_center(&first, "Release candidate");
        click(&ctx, &mut app, row);
        assert_eq!(app.selected.as_deref(), Some("1"));
        let ins = text_center(&frame(&ctx, &mut app, vec![]), "Overview");
        assert!(
            ins.x > 780.,
            "selected properties should be visible on the right"
        );
        app.view = View::Activity;
        let log = frame(&ctx, &mut app, vec![]);
        let _ = text_center(&log, "Clear log");
        assert!(!app.can_write());
        app.mutate(
            &ctx,
            Mutation {
                op: Op::Create,
                target: None,
                value: "do-not-create".into(),
                window: false,
            },
        );
        assert!(app.cli.is_none() && app.job.is_none());
    }
    #[test]
    fn close_is_deferred_only_during_mutation() {
        let ctx = egui::Context::default();
        let mut app = App::unconnected(
            &ctx,
            &Options {
                ..Default::default()
            },
        );
        for pending in [true, false] {
            app.mutation_pending = pending;
            let mut input = egui::RawInput::default();
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
            let out = ctx.run(input, |ctx| {
                if app.cli.is_none() && !app.rows.is_empty() {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if app.view == View::Activity {
                            app.activity(ui);
                        } else {
                            app.instances(ui, ctx);
                        }
                    });
                } else {
                    app.workspace(ctx);
                }
            });
            assert_eq!(
                out.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::CancelClose)),
                pending
            );
        }
    }
    #[test]
    fn virtual_inventory_does_not_paint_offscreen_rows() {
        let ctx = egui::Context::default();
        let mut app = App::unconnected(
            &ctx,
            &Options {
                lang: Some(Lang::En),
                path: Some(PathBuf::from("/nonexistent-modavd-gui-test")),
                ..Default::default()
            },
        );
        let template = test_rows().remove(0);
        app.set_rows(
            (0..5000)
                .map(|i| Row {
                    id: i.to_string(),
                    name: format!("TestDevice-{i:04}"),
                    ..template.clone()
                })
                .collect(),
        );
        for is_gallery in [false, true] {
            app.gallery = is_gallery;
            for _ in 0..2 {
                let out = frame(&ctx, &mut app, vec![]);
                let seen=out.shapes.iter().filter(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text.starts_with("TestDevice-"))).count();
                assert!(seen > 0 && seen < 36, "unexpected visible count: {seen}");
            }
        }
    }
    #[test]
    fn reports_replace_failed_or_stale_values_without_masking_other_errors() {
        let ctx = egui::Context::default();
        let mut app = App::unconnected(&ctx, &Options::default());
        app.error = Some("other workspace error".into());
        app.tx
            .send(Event::Components(Ok(vec![ComponentRow {
                name: "formerly present".into(),
                present: true,
                detail: String::new(),
            }])))
            .unwrap();
        app.receive();
        assert_eq!(app.components.as_ref().unwrap().as_ref().unwrap().len(), 1);
        app.tx
            .send(Event::Components(Err("checking failed".into())))
            .unwrap();
        app.receive();
        assert!(matches!(app.components, Some(Err(_))));
        app.tx.send(Event::Components(Ok(vec![]))).unwrap();
        app.receive();
        assert!(matches!(app.components,Some(Ok(ref rows)) if rows.is_empty()));
        assert_eq!(app.error.as_deref(), Some("other workspace error"));
    }
    #[test]
    fn handshake_error_log_is_accessible_without_a_cli() {
        let ctx = egui::Context::default();
        let mut app = App::unconnected(
            &ctx,
            &Options {
                lang: Some(Lang::En),
                ..Default::default()
            },
        );
        app.fault("Handshake failed.\nDetailed instructions only in activity log.".into());
        let _ = frame(&ctx, &mut app, vec![]);
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, text_center(&out, "Open logs"));
        assert!(app.cli.is_none() && app.view == View::Activity);
        assert!(app.logs.iter().any(|e| {
            e.msg
                .ends_with("Detailed instructions only in activity log.")
        }));
        let _ = text_center(&frame(&ctx, &mut app, vec![]), "Clear log");
    }
    #[test]
    fn new_disconnected_workspace_does_not_offer_fabricated_instances() {
        let ctx = egui::Context::default();
        let mut app = App::new(
            &ctx,
            Options {
                lang: Some(Lang::En),
                path: Some(PathBuf::from("/nonexistent-modavd-gui-test")),
                ..Default::default()
            },
        );
        let _ = frame(&ctx, &mut app, vec![]);
        let out = frame(&ctx, &mut app, vec![]);
        let _ = text_center(&out, "Connect to ModAVD");
        assert!(app.rows.is_empty());
    }
}
