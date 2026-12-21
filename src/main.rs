#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod backend;
use backend::{Cli, Instance};
use eframe::egui::{
    self, Align, Align2, Button, Color32, FontId, Frame, Layout, Margin, RichText, Sense, Stroke,
    Ui, Vec2, pos2, vec2,
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

const INK: Color32 = Color32::from_rgb(24, 41, 42);
const MUTED: Color32 = Color32::from_rgb(83, 104, 102);
const SEA: Color32 = Color32::from_rgb(11, 103, 91);
const NAV: Color32 = Color32::from_rgb(18, 46, 47);
const ACTIVE: Color32 = Color32::from_rgb(37, 73, 72);
const MINT: Color32 = Color32::from_rgb(127, 232, 192);
const PAGE: Color32 = Color32::from_rgb(243, 247, 245);
const LINE: Color32 = Color32::from_rgb(211, 223, 218);
const PALE: Color32 = Color32::from_rgb(227, 243, 235);
const AMBER: Color32 = Color32::from_rgb(142, 84, 18);
const RED: Color32 = Color32::from_rgb(165, 57, 48);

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
    fn matches(&self, search: &str) -> bool {
        let search = search.trim().to_lowercase();
        self.id.contains(&search)
            || self.name.to_lowercase().contains(&search)
            || self.engine.to_lowercase().contains(&search)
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
    fn color(self) -> Color32 {
        match self {
            Self::Offline => MUTED,
            Self::Online => SEA,
            Self::Busy => AMBER,
            Self::Unknown => RED,
        }
    }
}
fn demo_rows() -> Vec<Row> {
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
    demo: bool,
    path: Option<PathBuf>,
    executable: Option<PathBuf>,
    lang: Option<Lang>,
}
fn args() -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = std::env::args_os().skip(1);
    while let Some(raw) = it.next() {
        match raw.to_str() {
            Some("--demo") => o.demo = true,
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
                println!(
                    "ModAVD Rust Manager [--root DIRECTORY] [--cli FILE] [--lang en|zh] [--demo]\n--demo is strictly read-only and never invokes ModAVD."
                );
                std::process::exit(0)
            }
            _ => return Err(format!("Unrecognized option: {}", raw.to_string_lossy())),
        }
    }
    if o.demo && (o.path.is_some() || o.executable.is_some()) {
        return Err("--demo cannot be combined with a live CLI/root".into());
    }
    Ok(o)
}
fn configure(ctx: &egui::Context) -> bool {
    let mut style = egui::Style {
        visuals: egui::Visuals::light(),
        ..Default::default()
    };
    style.visuals.override_text_color = Some(INK);
    style.visuals.panel_fill = PAGE;
    style.visuals.window_fill = Color32::WHITE;
    style.visuals.selection.bg_fill = Color32::from_rgb(178, 225, 211);
    style.visuals.widgets.inactive.bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.weak_bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    style.spacing.button_padding = vec2(11., 7.);
    style.spacing.item_spacing = vec2(8., 8.);
    ctx.set_style(style);
    let windows = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Windows"));
    let files = [
        windows.join("Fonts/msyh.ttc"),
        windows.join("Fonts/simsun.ttc"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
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
    Refreshed(RowsResult),
    Mutated(Result<String, String>, RowsResult),
    Picked(Option<PathBuf>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Instances,
    Activity,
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
    forced_demo: bool,
    demo: bool,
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
    path_input: String,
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
        let cjk = configure(ctx);
        let lang = if cjk {
            o.lang
                .unwrap_or(if cfg!(windows) { Lang::Zh } else { Lang::En })
        } else {
            Lang::En
        };
        let (tx, rx) = mpsc::channel();
        let p = o.path;
        let exe = o.executable;
        let mut a = Self {
            lang,
            cjk,
            forced_demo: o.demo,
            demo: o.demo,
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
            path_input: p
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
        };
        if o.demo {
            a.load_demo();
        } else {
            a.connect(ctx, p, exe);
        }
        a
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
    fn load_demo(&mut self) {
        self.demo = true;
        self.set_rows(demo_rows());
        self.log(
            self.lang.t(
                "Read-only sample inventory loaded. No ModAVD commands are executed.",
                "已加载只读示例。此模式不会执行 ModAVD 命令。",
            ),
            false,
        );
    }
    fn set_rows(&mut self, mut rows: Vec<Row>) {
        rows.sort_by_key(|r| r.id.parse::<u64>().unwrap_or(u64::MAX));
        self.rows = rows;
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
        if self.forced_demo || self.job.is_some() {
            return;
        }
        let label = self.lang.t("Connecting", "正在连接");
        self.cli = None;
        self.rows.clear();
        self.selected = None;
        self.demo = false;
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
        if self.job.is_some() || self.demo {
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
        self.cli.is_some() && !self.demo && !self.forced_demo && !self.stale && self.job.is_none()
    }
    fn fault(&mut self, reason: String) {
        self.error = Some(reason.clone());
        self.log(reason, true);
    }
    fn picked(&mut self, ctx: &egui::Context) {
        if self.picking {
            return;
        }
        self.picking = true;
        let tx = self.tx.clone();
        let cx = ctx.clone();
        thread::spawn(move || {
            let p = rfd::FileDialog::new().pick_folder();
            let _ = tx.send(Event::Picked(p));
            cx.request_repaint();
        });
    }
    fn receive(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Diagnosed(result) => {
                    self.job = None;
                    self.view = View::Activity;
                    match result {
                        Ok(s) => self.log(s, false),
                        Err(e) => self.fault(e),
                    }
                }
                Event::Picked(p) => {
                    self.picking = false;
                    if let Some(p) = p {
                        self.path_input = p.to_string_lossy().into_owned();
                    }
                }
                Event::Connected(result) => {
                    self.job = None;
                    match result {
                        Ok((cli, version, rows)) => {
                            self.demo = false;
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
                            self.load_demo();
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
    fn visible(&self, row: &Row) -> bool {
        row.matches(&self.search)
            && match self.filter {
                Filter::All => true,
                Filter::Online => row.state() == State::Online,
                Filter::Offline => row.state() == State::Offline,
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
fn panel() -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(12)
        .inner_margin(16)
}
fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(MUTED));
}
fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.).strong().color(SEA));
}
fn action(ui: &mut Ui, text: &str, enabled: bool, primary: bool) -> egui::Response {
    let fill = if primary { SEA } else { Color32::WHITE };
    let fg = if primary { Color32::WHITE } else { INK };
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(text).color(fg).strong())
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, if primary { SEA } else { LINE }))
            .corner_radius(7),
    )
}
fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(38., 40.), Sense::hover());
    let p = ui.painter();
    let x = rect.left();
    let y = rect.top() + 1.;
    for (dy, c) in [
        (16., Color32::from_rgb(45, 131, 112)),
        (9., Color32::from_rgb(87, 197, 159)),
        (2., MINT),
    ] {
        let pts = vec![
            pos2(x + 1., y + dy + 8.),
            pos2(x + 18., y + dy),
            pos2(x + 35., y + dy + 8.),
            pos2(x + 18., y + dy + 16.),
        ];
        p.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
    }
}
fn nav_item(ui: &mut Ui, num: &str, label: &str, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 39.), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label)
    });
    let p = ui.painter();
    if active || resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, 7, ACTIVE);
    }
    if active {
        p.rect_filled(
            egui::Rect::from_min_size(rect.left_center() + vec2(0., -8.), vec2(3., 16.)),
            2,
            MINT,
        );
    }
    p.text(
        rect.left_center() + vec2(13., 0.),
        Align2::LEFT_CENTER,
        num,
        FontId::monospace(11.),
        if active { MINT } else { Color32::LIGHT_GRAY },
    );
    p.text(
        rect.left_center() + vec2(42., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.),
        Color32::WHITE,
    );
    resp.clicked()
}
fn circle_indicator(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(8., 14.), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
}
fn kpi(ui: &mut Ui, n: usize, label: &str, accent: Color32) {
    Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                circle_indicator(ui, accent);
                note(ui, label);
            });
            ui.label(RichText::new(n.to_string()).strong().color(INK).size(26.));
        });
}
fn status_pill(ui: &mut Ui, s: State, l: Lang) {
    Frame::new()
        .fill(match s {
            State::Online => PALE,
            State::Offline => PAGE,
            State::Busy => Color32::from_rgb(255, 241, 208),
            State::Unknown => Color32::from_rgb(250, 231, 228),
        })
        .corner_radius(6)
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(s.label(l))
                    .size(12.)
                    .strong()
                    .color(s.color()),
            );
        });
}
fn subline(ui: &mut Ui, title: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        note(ui, title);
        ui.label(RichText::new(value).strong().color(INK));
    });
}
fn filter_button(ui: &mut Ui, txt: &str, on: bool) -> bool {
    ui.add(
        Button::new(
            RichText::new(txt)
                .size(12.)
                .color(if on { SEA } else { MUTED }),
        )
        .fill(if on { PALE } else { Color32::TRANSPARENT })
        .stroke(Stroke::NONE)
        .corner_radius(6),
    )
    .clicked()
}
impl App {
    fn rail(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        egui::SidePanel::left("rail")
            .exact_width(184.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(NAV)
                    .inner_margin(Margin::symmetric(15, 21)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    brand(ui);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.label(
                            RichText::new("ModAVD")
                                .size(23.)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("RUST MANAGER")
                                .size(10.)
                                .monospace()
                                .color(MINT),
                        );
                    });
                });
                ui.add_space(38.);
                ui.label(
                    RichText::new(l.t("WORKSPACE", "工作区"))
                        .size(11.)
                        .color(MINT)
                        .strong(),
                );
                if nav_item(
                    ui,
                    "01",
                    l.t("Instances", "实例管理"),
                    self.view == View::Instances,
                ) {
                    self.view = View::Instances
                }
                if nav_item(
                    ui,
                    "02",
                    l.t("Activity", "操作记录"),
                    self.view == View::Activity,
                ) {
                    self.view = View::Activity
                }
                ui.add_space(17.);
                let bottom = ui.available_height();
                ui.add_space((bottom - 190.).max(4.));
                ui.label(
                    RichText::new(l.t("CONNECTION", "连接"))
                        .size(11.)
                        .strong()
                        .color(MINT),
                );
                ui.horizontal(|ui| {
                    circle_indicator(
                        ui,
                        if self.cli.is_some() {
                            MINT
                        } else {
                            Color32::from_rgb(242, 181, 104)
                        },
                    );
                    ui.label(
                        RichText::new(if self.demo {
                            l.t("Read-only demo", "只读演示")
                        } else if self.cli.is_some() {
                            l.t("Local CLI", "本地 CLI")
                        } else {
                            l.t("Not connected", "未连接")
                        })
                        .size(14.)
                        .strong()
                        .color(Color32::WHITE),
                    );
                });
                if ui
                    .add_enabled(
                        !self.forced_demo && self.job.is_none(),
                        Button::new(
                            RichText::new(l.t("Connect installation", "连接安装目录"))
                                .color(Color32::WHITE),
                        )
                        .fill(ACTIVE)
                        .corner_radius(6),
                    )
                    .clicked()
                {
                    self.open_connection = true
                }
                if ui
                    .add_enabled(
                        self.cli.is_some() && self.job.is_none() && !self.demo,
                        Button::new(
                            RichText::new(l.t("Run diagnostics", "运行诊断")).color(Color32::WHITE),
                        )
                        .fill(ACTIVE)
                        .corner_radius(6),
                    )
                    .clicked()
                {
                    if let Some(c) = self.cli.clone() {
                        self.launch(
                            ctx,
                            l.t("Checking installation", "正在检查安装环境"),
                            move || Event::Diagnosed(c.diagnose()),
                        );
                    }
                }
                ui.add_space(5.);
                if ui
                    .add_enabled(
                        self.cjk,
                        Button::new(
                            RichText::new(if self.cjk {
                                l.t("English / 中文", "中文 / English")
                            } else {
                                "English"
                            })
                            .size(12.)
                            .color(Color32::LIGHT_GRAY),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.lang = if self.lang == Lang::Zh {
                        Lang::En
                    } else {
                        Lang::Zh
                    }
                }
                ui.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .monospace()
                        .size(11.)
                        .color(Color32::LIGHT_GRAY),
                );
            });
    }
    fn banner(&mut self, ui: &mut Ui) {
        let l = self.lang;
        if self.demo {
            Frame::new()
                .fill(PALE)
                .corner_radius(7)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(l.t("DEMO", "演示"))
                                .monospace()
                                .color(SEA)
                                .strong(),
                        );
                        ui.label(l.t(
                            "Sample data only. No emulator or command is running.",
                            "仅展示示例数据，不会调用模拟器或执行命令。",
                        ));
                    });
                });
        }
        if let Some(msg) = self.error.as_ref() {
            let line = msg.lines().next().unwrap_or("");
            let preview: String = line.chars().take(160).collect();
            Frame::new()
                .fill(Color32::from_rgb(252, 237, 228))
                .corner_radius(7)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&preview).color(RED));
                        if ui.link(l.t("Details", "查看记录")).clicked() {
                            self.view = View::Activity
                        }
                    });
                });
        } else if let Some(s) = self.op_status.as_deref() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(l.t("Done", "已完成")).color(SEA).strong());
                note(ui, s);
            });
        }
    }
    fn instances(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        eyebrow(ui, "WORKSPACE    /    01");
        ui.horizontal_wrapped(|ui| {
            ui.heading(
                RichText::new(l.t("Instance library", "实例管理"))
                    .size(31.)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(
                    ui,
                    l.t("+  New instance", "+  新建实例"),
                    self.can_write(),
                    true,
                )
                .clicked()
                {
                    self.pick_op(Op::Create, None)
                }
            });
        });
        note(
            ui,
            l.t(
                "Manage Android environments in your local ModAVD installation.",
                "在一个工作区中管理本地 ModAVD 的 Android 实例。",
            ),
        );
        self.banner(ui);
        ui.add_space(2.);
        ui.columns(3, |c| {
            kpi(
                &mut c[0],
                self.rows.len(),
                l.t("Total instances", "全部实例"),
                INK,
            );
            kpi(
                &mut c[1],
                self.rows
                    .iter()
                    .filter(|r| r.state() == State::Online)
                    .count(),
                l.t("Online", "运行中"),
                SEA,
            );
            kpi(
                &mut c[2],
                self.rows
                    .iter()
                    .filter(|r| r.state() == State::Offline)
                    .count(),
                l.t("Offline", "已关机"),
                Color32::from_rgb(156, 150, 102),
            );
        });
        ui.add_space(4.);
        self.table(ui, ctx);
        if let Some(row) = self
            .rows
            .iter()
            .find(|r| Some(&r.id) == self.selected.as_ref() && self.visible(r))
            .cloned()
        {
            ui.add_space(2.);
            self.detail(ui, row);
        }
    }
    fn table(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        panel().show(ui,|ui|{ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui|{
                ui.label(RichText::new(l.t("Inventory","实例列表")).size(19.).strong());
                ui.separator();
                ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(150.).hint_text(l.t("Search name, ID, engine","搜索名称、编号、引擎")));
                if !self.search.is_empty()&&ui.small_button(l.t("Clear","清空")).clicked(){self.search.clear();}
                if action(ui,l.t("Refresh","刷新"),self.cli.is_some()&&self.job.is_none(),false).clicked(){self.refresh(ctx);}
                ui.add_enabled(self.cli.is_some(),egui::Checkbox::new(&mut self.auto_refresh,l.t("Auto (15s)","自动刷新（15 秒）")));
            });
            ui.horizontal(|ui|{for (f,label) in [(Filter::All,l.t("All","全部")),(Filter::Online,l.t("Online","运行中")),(Filter::Offline,l.t("Offline","已关机"))] { if filter_button(ui,label,self.filter==f){self.filter=f;}}});
            let ids:Vec<usize>=self.rows.iter().enumerate().filter_map(|(i,r)|self.visible(r).then_some(i)).collect();
            if !ids.iter().any(|&i|Some(&self.rows[i].id)==self.selected.as_ref()){self.selected=ids.first().map(|&i|self.rows[i].id.clone());}
            if ids.is_empty(){ui.add_space(12.);note(ui,if self.rows.is_empty(){l.t("No instances here yet. Connect an installation or create your first instance.","列表为空。请连接安装目录，或创建第一个实例。")}else{l.t("No matching instances. Try another name or clear the filters.","没有匹配的实例。试试其他名称或清除筛选。")});ui.add_space(8.);}
            else {
                let width=ui.available_width();let cap=if ctx.content_rect().height()>760.{252.}else{177.};
                egui::ScrollArea::vertical().id_salt("inventory-rows").max_height(cap).auto_shrink([false,true]).show(ui,|ui|{
                    for i in ids {let r=&self.rows[i];let s=r.state();let sel=self.selected.as_ref()==Some(&r.id);
                        let (rect,res)=ui.allocate_exact_size(vec2(ui.available_width().min(width),38.),Sense::click());
                        res.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,true,sel,&r.name));
                        let p=ui.painter();if sel{p.rect_filled(rect,6,PALE);}else if res.hovered()||res.has_focus(){p.rect_filled(rect,6,PAGE);}
                        let y=rect.center().y;let x=rect.left();let right=rect.right()-11.;
                        p.text(pos2(x+10.,y),Align2::LEFT_CENTER,format!("#{}",r.id),FontId::monospace(13.),MUTED);
                        let wide=rect.width()>445.;let name_end=if wide{right-197.}else{right-80.};
                        let name_rect=egui::Rect::from_min_max(pos2(x+59.,rect.top()),pos2(name_end.max(x+60.),rect.bottom()));
                        p.with_clip_rect(name_rect.intersect(ui.clip_rect())).text(pos2(x+60.,y),Align2::LEFT_CENTER,&r.name,FontId::proportional(15.),INK);
                        if wide{p.text(pos2(right-187.,y),Align2::LEFT_CENTER,&r.engine,FontId::monospace(12.),MUTED);}
                        p.circle_filled(pos2(right-70.,y),3.,s.color());p.text(pos2(right-58.,y),Align2::LEFT_CENTER,s.label(l),FontId::proportional(13.),s.color());
                        if res.on_hover_text(&r.name).clicked(){self.selected=Some(r.id.clone());}
                    }
                });
            }
        });
    }
    fn detail(&mut self, ui: &mut Ui, row: Row) {
        let l = self.lang;
        let s = row.state();
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            eyebrow(
                ui,
                l.t("INSPECTOR  /  SELECTED INSTANCE", "详情  /  当前实例"),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&row.name).size(22.).strong());
                status_pill(ui, s, l);
            });
            ui.horizontal_wrapped(|ui| {
                subline(ui, l.t("Index", "编号"), &format!("#{}", row.id));
                ui.separator();
                subline(ui, l.t("Engine", "引擎"), &row.engine);
                ui.separator();
                subline(
                    ui,
                    l.t("Android ready", "系统就绪"),
                    match row.booted {
                        Some(true) => l.t("Yes", "是"),
                        Some(false) => l.t("No", "否"),
                        None => l.t("Unknown", "未知"),
                    },
                );
                if let Some(cpu) = row.cpu {
                    ui.separator();
                    subline(ui, "CPU", &cpu.to_string());
                }
                if let Some(mem) = row.memory_mb {
                    ui.separator();
                    subline(ui, l.t("Memory", "内存"), &format!("{mem} MB"));
                }
                if let Some(fps) = row.fps {
                    ui.separator();
                    subline(ui, "FPS", &fps.to_string());
                }
                if !row.busy.is_empty() {
                    ui.separator();
                    subline(ui, l.t("Busy", "忙碌"), &row.busy);
                }
                if s == State::Unknown {
                    ui.separator();
                    subline(ui, l.t("CLI status", "CLI 状态"), &row.status);
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if action(
                    ui,
                    Op::Start.label(l),
                    self.can_write() && Op::Start.allowed(s),
                    true,
                )
                .clicked()
                {
                    self.pick_op(Op::Start, Some(row.clone()));
                }
                ui.add_enabled(
                    self.can_write() && s == State::Offline,
                    egui::Checkbox::new(&mut self.windowed, l.t("Show window", "显示窗口")),
                );
                for op in [Op::Stop, Op::Rename, Op::Clone] {
                    let button = action(ui, op.label(l), self.can_write() && op.allowed(s), false);
                    if button.clicked() {
                        self.pick_op(op, Some(row.clone()));
                    }
                }
            });
            if self.demo {
                note(
                    ui,
                    l.t(
                        "Instance commands are disabled in demo mode.",
                        "演示模式下不能执行实例操作。",
                    ),
                );
            } else if self.stale {
                note(
                    ui,
                    l.t(
                        "Data is stale. Refresh successfully before changing an instance.",
                        "实例列表已过期，请先成功刷新再进行更改。",
                    ),
                );
            } else if matches!(s, State::Unknown | State::Busy) {
                note(
                    ui,
                    l.t(
                        "Commands are disabled until a stable state is reported.",
                        "当前状态未稳定，暂时不能执行操作。",
                    ),
                );
            }
        });
    }
    fn activity(&mut self, ui: &mut Ui) {
        let l = self.lang;
        eyebrow(ui, "WORKSPACE    /    02");
        ui.heading(
            RichText::new(l.t("Activity log", "操作记录"))
                .size(31.)
                .strong(),
        );
        note(
            ui,
            l.t(
                "This session only. Newest events are shown first; timestamps are elapsed time.",
                "仅记录本次会话。最新事件在前，时间为打开工作区后的经过时间。",
            ),
        );
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {}",
                        self.logs.len(),
                        l.t("events", "条记录")
                    ))
                    .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button(l.t("Clear log", "清空记录")).clicked() {
                        self.logs.clear();
                    }
                });
            });
            ui.separator();
            if self.logs.is_empty() {
                note(ui, l.t("No events to show.", "暂无操作记录。"));
            }
            for item in &self.logs {
                ui.label(
                    RichText::new(format!("{}  /  #{:03}", item.time, item.seq))
                        .monospace()
                        .small()
                        .color(if item.err { RED } else { SEA }),
                );
                ui.label(&item.msg);
                ui.separator();
            }
        });
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        if self.open_connection {
            let mut accept = false;
            let mut close = false;
            let result=egui::Modal::new(egui::Id::new("connection")).show(ctx,|ui|{
                ui.set_width(435.);eyebrow(ui,"MODAVD   /   CLI");ui.heading(l.t("Connect an installation","连接安装目录"));note(ui,l.t("Choose your trusted, installed ModAVD package root containing tools/modavd.exe, or enter the official CLI path. Nothing is downloaded.","选择本机可信的 ModAVD 安装根目录（内含 tools/modavd.exe），或输入官方 CLI 的路径。不会下载任何文件。"));
                ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(f32::INFINITY).hint_text(l.t("Installation folder or CLI file","安装目录或 CLI 文件")));
                if ui.add_enabled(!self.picking,Button::new(l.t("Browse folder…","浏览目录…"))).clicked(){self.picked(ctx);}
                if let Some(cli)=self.cli.as_ref(){subline(ui,"CLI",&cli.path().display().to_string());}
                ui.separator();ui.horizontal(|ui|{if action(ui,l.t("Connect","连接"),!self.picking&&self.job.is_none()&&!self.path_input.trim().is_empty(),true).clicked(){accept=true;}
                    if action(ui,l.t("Cancel","取消"),!self.picking,false).clicked(){close=true;}});
            });
            if accept {
                self.open_connection = false;
                self.connect(ctx, Some(PathBuf::from(self.path_input.trim())), None);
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
            ui.label(RichText::new(prompt).color(INK));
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
impl App {
    fn workspace(&mut self, ctx: &egui::Context) {
        self.receive();
        if self.mutation_pending && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_blocked = true;
        }
        if self.auto_refresh
            && self.dialog.is_none()
            && !self.open_connection
            && self.job.is_none()
            && !self.demo
        {
            if self
                .updated
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(15))
            {
                self.refresh(ctx);
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.rail(ctx);
        let l = self.lang;
        egui::TopBottomPanel::bottom("status-bar")
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(17, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(job) = self.job.as_ref() {
                        ui.spinner();
                        ui.label(RichText::new(job).color(SEA).strong());
                        if self.close_blocked {ui.label(RichText::new(l.t("A command is still running. Wait for it to finish before closing.","操作仍在进行，请等它结束后再关闭窗口。")).strong().color(AMBER));}
                    } else {
                        circle_indicator(ui, if self.stale { AMBER } else { SEA });
                        note(
                            ui,
                            if self.demo {
                                l.t("Read-only workspace", "只读工作区")
                            } else if self.stale {
                                l.t("Refresh required", "请刷新")
                            } else {
                                l.t("Ready", "就绪")
                            },
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(cli) = self.cli.as_ref() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(cli.root().display().to_string())
                                        .monospace()
                                        .size(11.)
                                        .color(MUTED),
                                )
                                .truncate(),
                            );
                        } else {
                            note(ui, "MODAVD  /  LOCAL WORKSPACE");
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAGE)
                    .inner_margin(Margin::symmetric(23, 18)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.view {
                        View::Instances => self.instances(ui, ctx),
                        View::Activity => self.activity(ui),
                    });
            });
        self.dialogs(ctx);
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
            .with_inner_size(Vec2::new(1100., 780.))
            .with_min_inner_size(Vec2::new(740., 580.))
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
        let mut row = demo_rows().remove(1);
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
        let row = demo_rows().remove(2);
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
        ctx.run(input, |ctx| app.workspace(ctx))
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
    fn actual_demo_ui_can_select_navigate_and_never_executes() {
        let ctx = egui::Context::default();
        let mut app = App::new(
            &ctx,
            Options {
                demo: true,
                lang: Some(Lang::En),
                ..Default::default()
            },
        );
        let _ = frame(&ctx, &mut app, vec![]);
        let first = frame(&ctx, &mut app, vec![]);
        let row = text_center(&first, "Release candidate");
        click(&ctx, &mut app, row);
        assert_eq!(app.selected.as_deref(), Some("1"));
        let second = frame(&ctx, &mut app, vec![]);
        let activity = text_center(&second, "Activity");
        click(&ctx, &mut app, activity);
        let log = frame(&ctx, &mut app, vec![]);
        let _ = text_center(&log, "Activity log");
        assert!(!app.can_write());
        app.connect(
            &ctx,
            Some(PathBuf::from("/nonexistent/do-not-launch")),
            None,
        );
        app.mutate(
            &ctx,
            Mutation {
                op: Op::Create,
                target: None,
                value: "do-not-create".into(),
                window: false,
            },
        );
        assert!(app.demo && app.cli.is_none() && app.job.is_none());
    }
    #[test]
    fn close_is_deferred_only_during_mutation() {
        let ctx = egui::Context::default();
        let mut app = App::new(
            &ctx,
            Options {
                demo: true,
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
            let out = ctx.run(input, |ctx| app.workspace(ctx));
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
    fn filtering_uses_name_engine_and_id() {
        let r = demo_rows().remove(1);
        assert!(r.matches(" RELEASE "));
        assert!(r.matches("next"));
        assert!(r.matches("1"));
        assert!(!r.matches("missing"));
    }
}
