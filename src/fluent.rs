use super::*;

fn palette_style(ctx: &egui::Context, dark: bool) {
    let p = Palette::new(dark);
    let mut style = egui::Style {
        visuals: if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        },
        ..Default::default()
    };
    let v = &mut style.visuals;
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.canvas;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    for (widget, fill) in [
        (&mut v.widgets.inactive, p.surface),
        (&mut v.widgets.hovered, p.hover),
        (&mut v.widgets.active, p.selected),
        (&mut v.widgets.open, p.hover),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, p.line);
        widget.fg_stroke = Stroke::new(1.0_f32, p.ink);
        widget.corner_radius = 5.into();
    }
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.item_spacing = vec2(7., 5.);
    ctx.set_style(style);
}
pub(super) fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(Palette::ui(ui).muted).size(12.));
}
pub(super) fn eyebrow(ui: &mut Ui, text: &str) {
    note(ui, text)
}
pub(super) fn subline(ui: &mut Ui, title: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        note(ui, title);
        ui.label(value);
    });
}
pub(super) fn action(ui: &mut Ui, text: &str, enabled: bool, primary: bool) -> egui::Response {
    let b = if primary {
        Button::new(RichText::new(text).strong().color(Color32::from_gray(25)))
            .fill(CORAL)
            .stroke(Stroke::NONE)
    } else {
        Button::new(text)
    };
    ui.add_enabled(enabled, b.corner_radius(5))
}
fn flat(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, Button::new(text).frame(false).corner_radius(5))
}
fn scoped_error(ui: &mut Ui, msg: &str) {
    ui.label(RichText::new(msg).color(Palette::ui(ui).danger));
}
fn title(ui: &mut Ui, text: &str, detail: &str) {
    ui.label(RichText::new(text).size(27.).strong());
    note(ui, detail);
    ui.add_space(9.);
}
fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(10., 14.), Sense::hover());
    ui.painter().circle_filled(r.center(), 3., color);
}
fn tally(ui: &mut Ui, state: State, l: Lang) {
    let color = state.color(Palette::ui(ui));
    ui.horizontal(|ui| {
        dot(ui, color);
        ui.label(state.label(l));
    });
}
fn thin(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, c: Color32) {
    p.line_segment([a, b], Stroke::new(1.0_f32, c));
}
fn glyph(p: &egui::Painter, center: egui::Pos2, kind: u8, c: Color32) {
    let at = |x, y| center + vec2(x, y);
    let line = |a: (f32, f32), b: (f32, f32)| thin(p, at(a.0, a.1), at(b.0, b.1), c);
    let rect = |a, b, h, w| {
        p.rect_stroke(
            egui::Rect::from_min_size(at(a, b), vec2(w, h)),
            2,
            Stroke::new(1.0_f32, c),
            egui::StrokeKind::Inside,
        );
    };
    match kind {
        0 => {
            rect(-8., -7., 11., 16.);
            line((-4., 7.), (4., 7.));
            line((0., 4.), (0., 7.));
        }
        1 => {
            rect(-7., -6., 13., 14.);
            line((-7., -2.), (7., -2.));
            line((0., -6.), (0., -2.));
        }
        2 => {
            rect(-8., -5., 11., 16.);
            line((-8., 1.), (8., 1.));
            line((3., 4.), (5., 4.));
        }
        3 => {
            p.circle_stroke(center, 7.5, Stroke::new(1.0_f32, c));
            line((0., 0.), (0., -4.));
            line((0., 0.), (3., 2.));
        }
        4 => {
            rect(-7., -8., 16., 14.);
            for y in [-4., 0., 4.] {
                line((-4., y), (4., y));
            }
        }
        5 => {
            for (x, y) in [(-6., -6.), (1., -6.), (-6., 1.), (1., 1.)] {
                rect(x, y, 5., 5.);
            }
        }
        6 => {
            for y in [-4., 0., 4.] {
                line((-6., y), (6., y));
            }
        }
        7 => {
            line((-5., 0.), (5., 0.));
        }
        8 => rect(-5., -5., 10., 10.),
        9 => {
            line((-5., -5.), (5., 5.));
            line((5., -5.), (-5., 5.));
        }
        _ => {}
    }
}
fn icon(ui: &mut Ui, kind: u8, label: &str, sz: Vec2) -> egui::Response {
    let p = Palette::ui(ui);
    let (r, res) = ui.allocate_exact_size(sz, Sense::click_and_drag());
    if res.hovered() || res.has_focus() {
        ui.painter()
            .rect_filled(r, 4, if kind == 9 { p.danger } else { p.hover });
    }
    glyph(
        ui.painter(),
        r.center(),
        kind,
        if kind == 9 && res.hovered() {
            Color32::WHITE
        } else {
            p.ink
        },
    );
    res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    res.on_hover_text(label)
}
fn cell_text(p: &egui::Painter, r: egui::Rect, text: &str, sz: f32, c: Color32) {
    p.with_clip_rect(r.intersect(p.clip_rect())).text(
        r.left_center() + vec2(10., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(sz),
        c,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Id,
    Name,
    State,
    Engine,
    Resolution,
    Cpu,
    Memory,
    Fps,
}
impl Column {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Id => l.t("ID", "编号"),
            Self::Name => l.t("Name", "名称"),
            Self::State => l.t("State", "状态"),
            Self::Engine => l.t("Engine", "引擎"),
            Self::Resolution => l.t("Resolution", "分辨率"),
            Self::Cpu => "vCPU",
            Self::Memory => l.t("Memory", "内存"),
            Self::Fps => l.t("Frame rate", "帧率"),
        }
    }
    fn sort(self) -> Option<(SortOrder, SortOrder)> {
        Some(match self {
            Self::Id => (SortOrder::IdAsc, SortOrder::IdDesc),
            Self::Name => (SortOrder::NameAsc, SortOrder::NameDesc),
            Self::State => (SortOrder::StatusAsc, SortOrder::StatusDesc),
            Self::Engine => (SortOrder::EngineAsc, SortOrder::EngineDesc),
            _ => return None,
        })
    }
}
fn columns(w: f32) -> Vec<(Column, f32)> {
    let mut fixed = 102.;
    let opts = [
        (505., Column::Id, 64.),
        (530., Column::Engine, 89.),
        (630., Column::Resolution, 112.),
        (770., Column::Memory, 85.),
        (850., Column::Cpu, 65.),
        (910., Column::Fps, 76.),
    ];
    for (min, _, dw) in opts {
        if w >= min {
            fixed += dw;
        }
    }
    let mut cols = Vec::with_capacity(8);
    if w >= 505. {
        cols.push((Column::Id, 64.));
    }
    cols.extend([(Column::Name, (w - fixed).max(64.)), (Column::State, 102.)]);
    for col in [
        Column::Engine,
        Column::Resolution,
        Column::Cpu,
        Column::Memory,
        Column::Fps,
    ] {
        if let Some((min, _, width)) = opts.into_iter().find(|(_, c, _)| *c == col)
            && w >= min
        {
            cols.push((col, width));
        }
    }
    cols
}
fn table_header(ui: &mut Ui, w: f32, cols: &[(Column, f32)], order: &mut SortOrder, l: Lang) {
    let p = Palette::ui(ui);
    let (r, _) = ui.allocate_exact_size(vec2(w, 35.), Sense::hover());
    let mut x = r.left();
    for (i, (col, width)) in cols.iter().copied().enumerate() {
        let cell = egui::Rect::from_min_size(pos2(x, r.top() + 7.), vec2(width, 21.));
        if i > 0 {
            thin(ui.painter(), cell.left_top(), cell.left_bottom(), p.line);
        }
        let mut name = col.label(l).to_owned();
        if let Some((asc, desc)) = col.sort() {
            if *order == asc {
                name.push_str(" ↑");
            } else if *order == desc {
                name.push_str(" ↓");
            }
            if ui
                .interact(cell, egui::Id::new(("sort", i)), Sense::click())
                .on_hover_text(col.label(l))
                .clicked()
            {
                *order = if *order == asc { desc } else { asc };
            }
        }
        cell_text(ui.painter(), cell, &name, 12., p.muted);
        x += width;
    }
    thin(ui.painter(), r.left_bottom(), r.right_bottom(), p.line);
}
fn table_row(
    ui: &mut Ui,
    row: &Row,
    w: f32,
    cols: &[(Column, f32)],
    selected: bool,
    l: Lang,
) -> egui::Response {
    let p = Palette::ui(ui);
    let (r, res) = ui.allocate_exact_size(vec2(w, 45.), Sense::click());
    res.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &row.name)
    });
    if selected || res.hovered() || res.has_focus() {
        ui.painter()
            .rect_filled(r, 5, if selected { p.selected } else { p.hover });
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 14.)),
            1,
            CORAL,
        );
    }
    let mut x = r.left();
    let dash = "—";
    for &(col, width) in cols {
        let cell = egui::Rect::from_min_size(pos2(x, r.top()), vec2(width, r.height()));
        match col {
            Column::Id => cell_text(ui.painter(), cell, &format!("#{}", row.id), 13., p.muted),
            Column::Name => cell_text(ui.painter(), cell, &row.name, 14., p.ink),
            Column::State => {
                let color = row.state().color(p);
                ui.painter()
                    .circle_filled(cell.left_center() + vec2(12., 0.), 3., color);
                cell_text(
                    ui.painter(),
                    cell.translate(vec2(14., 0.)),
                    row.state().label(l),
                    12.,
                    p.ink,
                );
            }
            Column::Engine => cell_text(ui.painter(), cell, &row.engine, 12., p.muted),
            Column::Resolution => cell_text(
                ui.painter(),
                cell,
                row.resolution.as_deref().unwrap_or(dash),
                12.,
                p.muted,
            ),
            Column::Cpu => cell_text(
                ui.painter(),
                cell,
                &row.cpu
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| dash.into()),
                12.,
                p.muted,
            ),
            Column::Memory => cell_text(
                ui.painter(),
                cell,
                &row.memory_mb
                    .map(|v| format!("{v} MB"))
                    .unwrap_or_else(|| dash.into()),
                12.,
                p.muted,
            ),
            Column::Fps => cell_text(
                ui.painter(),
                cell,
                &row.fps
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| dash.into()),
                12.,
                p.muted,
            ),
        }
        x += width;
    }
    res.on_hover_text(&row.name)
}
fn card(ui: &mut Ui, row: &Row, w: f32, h: f32, selected: bool, l: Lang) -> egui::Response {
    let p = Palette::ui(ui);
    let (r, res) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    res.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &row.name)
    });
    let paint = ui.painter();
    paint.rect(
        r,
        7,
        p.surface,
        Stroke::new(1.0_f32, if selected { CORAL } else { p.line }),
        egui::StrokeKind::Inside,
    );
    let preview = egui::Rect::from_min_max(
        r.left_top() + vec2(6., 6.),
        r.right_bottom() - vec2(6., 85.),
    );
    paint.rect_filled(preview, 4, p.chrome);
    glyph(paint, preview.center() - vec2(0., 9.), 0, p.muted);
    paint.text(
        preview.center() + vec2(0., 18.),
        Align2::CENTER_CENTER,
        l.t("Live preview unavailable", "未接入实时画面"),
        FontId::proportional(12.),
        p.muted,
    );
    let r1 = egui::Rect::from_min_size(pos2(r.left(), preview.bottom() + 9.), vec2(w, 24.));
    cell_text(paint, r1, &row.name, 15., p.ink);
    let r2 = r1.translate(vec2(0., 27.));
    let state = row.state();
    cell_text(
        paint,
        r2,
        &format!("#{}   ·   {}   ·   {}", row.id, row.engine, state.label(l)),
        12.,
        state.color(p),
    );
    res.on_hover_text(&row.name)
}
impl App {
    fn chrome(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        let p = Palette::new(self.previous_dark.unwrap_or(false));
        let width = ctx.content_rect().width();
        egui::TopBottomPanel::top("chrome")
            .exact_height(48.)
            .frame(Frame::new().fill(p.chrome))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0., 0.);
                ui.horizontal_centered(|ui| {
                    if self.cli.is_some()
                        && icon(ui, 6, l.t("Toggle navigation", "切换导航"), vec2(46., 42.))
                            .clicked()
                    {
                        if width >= 920. {
                            self.rail_expanded = !self.rail_expanded;
                        } else {
                            self.rail_overlay = !self.rail_overlay;
                        }
                    }
                    ui.add_space(7.);
                    let (brand, _) = ui.allocate_exact_size(vec2(17., 28.), Sense::hover());
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(brand.center(), vec2(14., 14.)),
                        4,
                        CORAL,
                    );
                    let center = brand.center();
                    for d in [-3., 0., 3.] {
                        thin(
                            ui.painter(),
                            center + vec2(-3.5, d),
                            center + vec2(3.5, d),
                            Color32::from_gray(40),
                        );
                    }
                    ui.add_space(8.);
                    let drag = ui
                        .label(RichText::new("ModAVD Manager").size(13.).strong())
                        .interact(Sense::click_and_drag());
                    if drag.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag.double_clicked() {
                        Self::maximize(ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon(ui, 9, l.t("Close", "关闭"), vec2(46., 44.)).clicked() {
                            if self.mutation_pending {
                                self.close_blocked = true;
                            } else {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        if icon(
                            ui,
                            8,
                            l.t("Maximize or restore", "最大化或还原"),
                            vec2(46., 44.),
                        )
                        .clicked()
                        {
                            Self::maximize(ctx);
                        }
                        if icon(ui, 7, l.t("Minimize", "最小化"), vec2(46., 44.)).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        let edit_width = if width > 900. {
                            244.
                        } else if width > 700. {
                            174.
                        } else {
                            0.
                        };
                        if self.view == View::Instances && self.cli.is_some() {
                            ui.add_space(12.);
                            if edit_width > 0. {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search)
                                        .hint_text(l.t("Search emulators", "搜索模拟器"))
                                        .desired_width(edit_width)
                                        .margin(Margin::symmetric(9, 7)),
                                );
                            } else {
                                ui.menu_button(l.t("Search", "搜索"), |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.search)
                                            .hint_text(l.t("Search emulators", "搜索模拟器"))
                                            .desired_width(194.),
                                    );
                                    if !self.search.is_empty()
                                        && ui.button(l.t("Clear search", "清除搜索")).clicked()
                                    {
                                        self.search.clear();
                                    }
                                });
                            }
                        }
                        let (r, res) = ui.allocate_exact_size(
                            vec2(ui.available_width().max(0.), 44.),
                            Sense::click_and_drag(),
                        );
                        let _ = r;
                        if res.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if res.double_clicked() {
                            Self::maximize(ctx);
                        }
                    });
                });
            });
    }
    fn maximize(ctx: &egui::Context) {
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
    fn navigate(&mut self, ui: &mut Ui, wide: bool) {
        let p = Palette::ui(ui);
        for (i, view) in View::ALL.into_iter().enumerate() {
            if view == View::Settings {
                ui.add_space((ui.available_height() - 45.).max(8.));
            }
            let label = view.labels(self.lang);
            let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 39.), Sense::click());
            let active = view == self.view;
            if active || res.hovered() {
                ui.painter()
                    .rect_filled(r, 5, if active { p.selected } else { p.hover });
            }
            if active {
                ui.painter().rect_filled(
                    egui::Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 17.)),
                    1,
                    CORAL,
                );
            }
            glyph(
                ui.painter(),
                r.left_center() + vec2(18., 0.),
                i as u8,
                p.ink,
            );
            if wide {
                ui.painter().text(
                    r.left_center() + vec2(39., 0.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(14.),
                    p.ink,
                );
            }
            res.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label)
            });
            if res.on_hover_text(label).clicked() {
                self.view = view;
                self.rail_overlay = false;
            }
        }
    }
    fn rail(&mut self, ctx: &egui::Context) -> f32 {
        if self.cli.is_none() {
            return 0.;
        }
        let width = ctx.content_rect().width();
        let w = if width >= 920. && self.rail_expanded {
            204.
        } else if width < 590. {
            0.
        } else {
            48.
        };
        if w > 0. {
            let p = Palette::new(self.previous_dark.unwrap_or(false));
            egui::SidePanel::left("rail")
                .exact_width(w)
                .resizable(false)
                .frame(
                    Frame::new()
                        .fill(p.chrome)
                        .inner_margin(Margin::symmetric(6, 8)),
                )
                .show(ctx, |ui| self.navigate(ui, w > 48.));
        }
        w
    }
    fn footer(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        let p = Palette::new(self.previous_dark.unwrap_or(false));
        if self.job.is_none() && self.error.is_none() && self.op_status.is_none() {
            return;
        }
        egui::TopBottomPanel::bottom("job")
            .frame(
                Frame::new()
                    .fill(p.chrome)
                    .inner_margin(Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let p = Palette::ui(ui);
                    if let Some(job) = self.job.as_deref() {
                        ui.spinner();
                        ui.label(job);
                    }
                    if self.close_blocked {
                        ui.label(
                            RichText::new(l.t(
                                "Wait for the operation before closing.",
                                "请等操作结束后再关闭。",
                            ))
                            .color(p.amber),
                        );
                    }
                    if let Some(err) = self.error.as_deref() {
                        let preview: String =
                            err.lines().next().unwrap_or("").chars().take(141).collect();
                        ui.label(RichText::new(preview).color(p.danger));
                    } else if let Some(ok) = self.op_status.as_deref() {
                        note(ui, ok);
                    }
                    if self.cli.is_some()
                        && ui.small_button(l.t("Task center", "任务中心")).clicked()
                    {
                        self.view = View::Activity;
                    }
                });
            });
    }
    fn disconnected(&mut self, ui: &mut Ui) {
        let l = self.lang;
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space((ui.available_height() * 0.20).clamp(16., 110.));
            ui.set_max_width(490.);
            ui.label(
                RichText::new(l.t("Connect to ModAVD", "连接 ModAVD"))
                    .size(27.)
                    .strong(),
            );
            ui.add_space(5.);
            note(
                ui,
                l.t(
                    "Choose a local ModAVD installation to see your emulators.",
                    "选择本机的 ModAVD 安装目录后，即可查看模拟器实例。",
                ),
            );
            ui.add_space(12.);
            if action(
                ui,
                l.t("Choose installation", "选择安装目录"),
                self.job.is_none(),
                true,
            )
            .clicked()
            {
                self.open_connection = true;
            }
            if action(ui, l.t("Settings", "设置"), true, false).clicked() {
                self.view = View::Settings;
            }
            if !self.logs.is_empty() && ui.link(l.t("Open logs", "查看日志")).clicked() {
                self.view = View::Activity;
            }
        });
    }
    fn view_commands(&mut self, ui: &mut Ui, selected: bool, wide: bool) {
        let l = self.lang;
        egui::ComboBox::from_id_salt("filter")
            .width(72.)
            .selected_text(match self.filter {
                Filter::All => l.t("Filter", "筛选"),
                Filter::Online => l.t("Online", "运行中"),
                Filter::Offline => l.t("Offline", "已关机"),
            })
            .show_ui(ui, |ui| {
                for (f, key) in [
                    (Filter::All, l.t("All", "全部")),
                    (Filter::Online, l.t("Online", "运行中")),
                    (Filter::Offline, l.t("Offline", "已关机")),
                ] {
                    ui.selectable_value(&mut self.filter, f, key);
                }
            });
        if action(
            ui,
            if self.gallery {
                l.t("List", "列表")
            } else {
                l.t("Gallery", "画廊")
            },
            true,
            false,
        )
        .clicked()
        {
            self.gallery = !self.gallery;
        }
        if selected && flat(ui, l.t("Details", "详情"), true).clicked() {
            if wide {
                let toggle = if self.gallery {
                    &mut self.gallery_inspector
                } else {
                    &mut self.inspector
                };
                *toggle = !*toggle;
            } else {
                self.detail_overlay = true;
                ui.close();
            }
        }
    }
    fn choices(&mut self, ui: &mut Ui, ctx: &egui::Context, current: Option<&Row>, wide: bool) {
        let l = self.lang;
        let w = ui.available_width();
        let p = Palette::ui(ui);
        Frame::new()
            .fill(p.surface)
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 38.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if action(
                            ui,
                            l.t("+  New emulator", "+  新建模拟器"),
                            self.can_write(),
                            true,
                        )
                        .clicked()
                        {
                            self.pick_op(Op::Create, None);
                        }
                        if let Some(r) = current {
                            let op = if r.state() == State::Online {
                                Op::Stop
                            } else {
                                Op::Start
                            };
                            if flat(ui, op.label(l), self.can_write() && op.allowed(r.state()))
                                .clicked()
                            {
                                self.pick_op(op, Some(r.clone()));
                            }
                            if w >= 620. {
                                for op in [Op::Rename, Op::Clone] {
                                    if flat(
                                        ui,
                                        op.label(l),
                                        self.can_write() && op.allowed(r.state()),
                                    )
                                    .clicked()
                                    {
                                        self.pick_op(op, Some(r.clone()));
                                    }
                                }
                            }
                        }
                        if flat(ui, l.t("Refresh", "刷新"), self.job.is_none()).clicked() {
                            self.refresh(ctx);
                        }
                        if w >= 510. {
                            self.view_commands(ui, current.is_some(), wide);
                        } else {
                            ui.menu_button(l.t("View", "视图"), |ui| {
                                self.view_commands(ui, current.is_some(), wide)
                            });
                        }
                    },
                );
            });
        ui.separator();
    }
    fn inspector(&mut self, ui: &mut Ui, r: &Row) {
        let l = self.lang;
        let s = r.state();
        let p = Palette::ui(ui);
        ui.label(RichText::new(&r.name).size(20.).strong());
        tally(ui, s, l);
        ui.add_space(7.);
        ui.separator();
        note(ui, l.t("Overview", "概览"));
        subline(ui, l.t("Index", "编号"), &format!("#{}", r.id));
        subline(ui, l.t("Engine", "引擎"), &r.engine);
        if let Some(v) = &r.resolution {
            subline(ui, l.t("Resolution", "分辨率"), v);
        }
        if let Some(v) = r.cpu {
            subline(ui, "vCPU", &v.to_string());
        }
        if let Some(v) = r.memory_mb {
            subline(ui, l.t("Memory", "内存"), &format!("{v} MB"));
        }
        if let Some(v) = r.fps {
            subline(ui, l.t("Frame rate", "帧率"), &format!("{v} FPS"));
        }
        subline(
            ui,
            l.t("Android ready", "系统就绪"),
            match r.booted {
                Some(true) => l.t("Yes", "是"),
                Some(false) => l.t("No", "否"),
                None => l.t("Unknown", "未知"),
            },
        );
        if !r.busy.is_empty() {
            subline(ui, l.t("Busy", "忙碌"), &r.busy);
        }
        if s == State::Unknown {
            subline(ui, l.t("CLI status", "CLI 状态"), &r.status);
        }
        ui.add_space(7.);
        ui.separator();
        ui.add_enabled(
            self.can_write() && s == State::Offline,
            egui::Checkbox::new(
                &mut self.windowed,
                l.t("Show window on start", "启动时显示窗口"),
            ),
        );
        ui.horizontal_wrapped(|ui| {
            for op in [Op::Start, Op::Stop, Op::Rename, Op::Clone] {
                if flat(ui, op.label(l), self.can_write() && op.allowed(s)).clicked() {
                    self.detail_overlay = false;
                    self.pick_op(op, Some(r.clone()));
                }
            }
        });
        if self.stale {
            ui.label(
                RichText::new(l.t(
                    "Refresh before changing an instance.",
                    "请刷新实例列表后再操作。",
                ))
                .color(p.amber),
            );
        }
    }
    fn listing(&mut self, ui: &mut Ui) -> Option<(String, bool)> {
        let l = self.lang;
        let w = ui.available_width();
        let mut picked = None;
        let cols = if self.gallery { Vec::new() } else { columns(w) };
        if !self.gallery {
            table_header(ui, w, &cols, &mut self.sort, l);
        }
        let ids = self
            .index
            .indices(&self.rows, &self.search, self.filter, self.sort);
        if ids.is_empty() {
            ui.add_space(15.);
            note(
                ui,
                if self.stale {
                    l.t(
                        "Inventory unavailable. Refresh the list to retry.",
                        "未能读取实例列表。请刷新重试。",
                    )
                } else if self.rows.is_empty() {
                    l.t(
                        "No emulators found in this installation.",
                        "当前安装目录没有模拟器实例。",
                    )
                } else {
                    l.t("No emulators match this search.", "没有匹配的实例。")
                },
            );
        } else if self.gallery {
            let layout = GalleryLayout::for_width(w);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = GalleryLayout::GAP;
                egui::ScrollArea::vertical()
                    .id_salt("emulator-gallery")
                    .auto_shrink([false, false])
                    .show_rows(
                        ui,
                        layout.row_height,
                        layout.row_count(ids.len()),
                        |ui, row_range| {
                            for row in row_range {
                                let range = layout.items_for_rows(row..row + 1, ids.len());
                                ui.horizontal(|ui| {
                                    ui.add_space(GalleryLayout::PAD);
                                    ui.spacing_mut().item_spacing.x = GalleryLayout::GAP;
                                    for offset in range {
                                        let r = &self.rows[ids[offset]];
                                        let res = card(
                                            ui,
                                            r,
                                            layout.card_width,
                                            layout.row_height,
                                            self.selected.as_ref() == Some(&r.id),
                                            l,
                                        );
                                        if res.clicked() || res.double_clicked() {
                                            picked = Some((r.id.clone(), res.double_clicked()));
                                        }
                                    }
                                });
                            }
                        },
                    );
            });
        } else {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                egui::ScrollArea::vertical()
                    .id_salt("emulator-table")
                    .auto_shrink([false, false])
                    .show_rows(ui, 45., ids.len(), |ui, range| {
                        for slot in range {
                            let r = &self.rows[ids[slot]];
                            let res = table_row(
                                ui,
                                r,
                                w,
                                &cols,
                                self.selected.as_ref() == Some(&r.id),
                                l,
                            );
                            if res.clicked() || res.double_clicked() {
                                picked = Some((r.id.clone(), res.double_clicked()));
                            }
                        }
                    });
            });
        }
        picked
    }
    pub(super) fn instances(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        let p = Palette::ui(ui);
        let wide = ui.available_width() + 18. >= 800.;
        let first = self
            .index
            .indices(&self.rows, &self.search, self.filter, self.sort)
            .first()
            .copied();
        let selected = self
            .selected
            .as_deref()
            .and_then(|id| self.index.locate(id))
            .map(|x| x.0)
            .or(first)
            .map(|i| self.rows[i].clone());
        self.selected = selected.as_ref().map(|r| r.id.clone());
        self.choices(ui, ctx, selected.as_ref(), wide);
        if self.stale && !self.rows.is_empty() {
            note(
                ui,
                l.t(
                    "Showing the last successful result. Refresh to enable operations.",
                    "正显示上一次成功读取的结果。请刷新后再操作。",
                ),
            );
        }
        let dock = wide
            && (if self.gallery {
                self.gallery_inspector
            } else {
                self.inspector
            });
        let click = if let (true, Some(r)) = (dock, selected.as_ref()) {
            let mut picked = None;
            let h = ui.available_height();
            ui.horizontal_top(|ui| {
                let list = (ui.available_width() - 242. - 14.).max(180.);
                ui.allocate_ui_with_layout(vec2(list, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_max_width(list);
                    picked = self.listing(ui);
                });
                ui.allocate_ui_with_layout(vec2(242., h), Layout::top_down(Align::Min), |ui| {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.line))
                        .inner_margin(Margin::symmetric(14, 14))
                        .show(ui, |ui| {
                            ui.set_width(212.);
                            ui.set_min_height((h - 30.).max(0.));
                            egui::ScrollArea::vertical()
                                .id_salt("inspector-scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.inspector(ui, r));
                        });
                });
            });
            picked
        } else {
            self.listing(ui)
        };
        if let Some((id, details)) = click {
            self.selected = Some(id);
            if details {
                if wide {
                    if self.gallery {
                        self.gallery_inspector = true;
                    } else {
                        self.inspector = true;
                    }
                } else {
                    self.detail_overlay = true;
                }
            }
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        let l = self.lang;
        title(
            ui,
            l.t("Settings", "设置"),
            l.t(
                "Manager preferences and local connection",
                "管理器偏好与本地连接",
            ),
        );
        ui.label(RichText::new(l.t("Appearance", "外观")).strong());
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.theme,
                ThemeChoice::System,
                l.t("Use system setting", "跟随系统"),
            );
            ui.selectable_value(&mut self.theme, ThemeChoice::Light, l.t("Light", "浅色"));
            ui.selectable_value(&mut self.theme, ThemeChoice::Dark, l.t("Dark", "深色"));
        });
        ui.separator();
        ui.label(RichText::new(l.t("Language", "语言")).strong());
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.lang, Lang::En, "English");
            ui.add_enabled_ui(self.cjk, |ui| {
                ui.selectable_value(&mut self.lang, Lang::Zh, "简体中文");
            });
        });
        if !self.cjk {
            note(ui, "Install a CJK font to enable Simplified Chinese.");
        }
        ui.separator();
        ui.label(RichText::new(l.t("Local installation", "本地安装")).strong());
        if let Some(c) = self.cli.as_ref() {
            note(ui, &c.root().display().to_string());
        }
        if action(
            ui,
            l.t("Change installation", "更换安装目录"),
            self.job.is_none(),
            false,
        )
        .clicked()
        {
            self.open_connection = true;
        }
        ui.add_enabled(
            self.cli.is_some(),
            egui::Checkbox::new(
                &mut self.auto_refresh,
                l.t(
                    "Refresh the emulator list every 15 seconds",
                    "每 15 秒刷新模拟器列表",
                ),
            ),
        );
        note(
            ui,
            concat!("ModAVD Rust Manager  ", env!("CARGO_PKG_VERSION")),
        );
        if self.cli.is_none() && ui.button(l.t("Back to connection", "返回连接")).clicked() {
            self.view = View::Instances;
        }
    }
    pub(super) fn activity(&mut self, ui: &mut Ui) {
        let l = self.lang;
        title(
            ui,
            l.t("Task center", "任务中心"),
            l.t(
                "Operations performed by this window, newest first.",
                "仅显示当前窗口发起的操作，最新记录在前。",
            ),
        );
        if self.cli.is_none() && ui.link(l.t("Back to connection", "返回连接")).clicked() {
            self.view = View::Instances;
        }
        if ui.button(l.t("Clear log", "清空记录")).clicked() {
            self.logs.clear();
        }
        if self.logs.is_empty() {
            note(ui, l.t("No operations yet.", "暂无操作。"));
        }
        for e in &self.logs {
            ui.separator();
            ui.label(
                RichText::new(format!("{}  /  #{:03}", e.time, e.seq))
                    .monospace()
                    .color(if e.err {
                        Palette::ui(ui).danger
                    } else {
                        Palette::ui(ui).muted
                    }),
            );
            ui.label(&e.msg);
        }
    }
    fn diagnostics_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        title(
            ui,
            l.t("Diagnostics & logs", "诊断与日志"),
            l.t(
                "Check the host and the installed CLI without starting an emulator.",
                "检查宿主机与已安装的 CLI，不启动模拟器。",
            ),
        );
        if action(
            ui,
            l.t("Run diagnostics", "运行诊断"),
            self.cli.is_some() && self.job.is_none(),
            true,
        )
        .clicked()
            && let Some(cli) = self.cli.clone()
        {
            self.diagnostics = None;
            self.launch(
                ctx,
                l.t("Checking installation", "正在检查安装环境"),
                move || Event::Diagnosed(cli.diagnose()),
            );
        }
        ui.separator();
        if let Some(Ok(text)) = self.diagnostics.as_ref() {
            ui.add(egui::Label::new(RichText::new(text).monospace()).selectable(true));
        } else if let Some(Err(e)) = self.diagnostics.as_ref() {
            scoped_error(ui, e);
        } else {
            note(
                ui,
                l.t(
                    "Run a check to see the results here.",
                    "运行诊断后，结果将在这里显示。",
                ),
            );
        }
        if ui.link(l.t("Open Task center", "打开任务中心")).clicked() {
            self.view = View::Activity;
        }
    }
    fn components_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        title(
            ui,
            l.t("Engine components", "引擎组件"),
            l.t(
                "Installed component report from the official ModAVD CLI.",
                "显示官方 ModAVD CLI 报告的组件状态。",
            ),
        );
        if action(
            ui,
            l.t("Check components", "检查组件"),
            self.cli.is_some() && self.job.is_none(),
            true,
        )
        .clicked()
            && let Some(cli) = self.cli.clone()
        {
            self.components = None;
            self.launch(
                ctx,
                l.t("Checking components", "正在检查组件"),
                move || Event::Components(cli.components()),
            );
        }
        ui.separator();
        if let Some(Ok(rows)) = self.components.as_ref() {
            if rows.is_empty() {
                note(ui, l.t("No components reported.", "CLI 未返回组件。"));
            }
            for row in rows {
                ui.horizontal_wrapped(|ui| {
                    let p = Palette::ui(ui);
                    dot(ui, if row.present { p.running } else { p.amber });
                    ui.label(RichText::new(&row.name).strong());
                    ui.label(if row.present {
                        l.t("Ready", "就绪")
                    } else {
                        l.t("Not ready", "未就绪")
                    });
                    note(ui, &row.detail);
                });
                ui.separator();
            }
        } else if let Some(Err(e)) = self.components.as_ref() {
            scoped_error(ui, e);
        } else {
            note(
                ui,
                l.t(
                    "Check the installation to load its component list.",
                    "检查安装后将显示组件列表。",
                ),
            );
        }
    }
    fn storage_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l = self.lang;
        title(
            ui,
            l.t("Storage space", "存储空间"),
            l.t(
                "Disk usage reported by ModAVD for this installation.",
                "显示 ModAVD 所报告的本安装目录实际磁盘占用。",
            ),
        );
        if action(
            ui,
            l.t("Measure disk usage", "统计磁盘用量"),
            self.cli.is_some() && self.job.is_none(),
            true,
        )
        .clicked()
            && let Some(cli) = self.cli.clone()
        {
            self.storage = None;
            self.launch(
                ctx,
                l.t("Measuring storage", "正在统计磁盘用量"),
                move || Event::Storage(cli.usage()),
            );
        }
        ui.separator();
        if let Some(Ok(r)) = self.storage.as_ref() {
            for (label, n) in [
                (l.t("Total", "合计"), r.total_bytes),
                (l.t("Emulators", "模拟器"), r.instances_bytes),
                (l.t("Components", "组件"), r.components_bytes),
                (l.t("Cache", "缓存"), r.cache_bytes),
                (l.t("Logs", "日志"), r.logs_bytes),
                (l.t("Other", "其他"), r.other_bytes),
            ] {
                subline(ui, label, &format_bytes(n));
            }
            if let Some(free) = r.free_bytes {
                subline(ui, l.t("Free space", "可用空间"), &format_bytes(free));
            }
            if r.unreadable > 0 || r.skipped_links > 0 {
                note(
                    ui,
                    &format!(
                        "{}: {}  ·  {}: {}",
                        l.t("Unreadable", "不可读取"),
                        r.unreadable,
                        l.t("Links skipped", "跳过链接"),
                        r.skipped_links
                    ),
                );
            }
            ui.separator();
            for x in &r.instances {
                subline(
                    ui,
                    &format!("#{}", x.id),
                    &format!(
                        "{} · {} {} · {} {} · {} {}",
                        format_bytes(x.total_bytes),
                        l.t("Data", "数据"),
                        format_bytes(x.data_bytes),
                        l.t("Overlay", "覆盖层"),
                        format_bytes(x.overlay_bytes),
                        l.t("Other", "其他"),
                        format_bytes(x.other_bytes)
                    ),
                );
            }
        } else if let Some(Err(e)) = self.storage.as_ref() {
            scoped_error(ui, e);
        } else {
            note(
                ui,
                l.t(
                    "Measure when needed. The installation is not scanned automatically.",
                    "按需统计，不会自动扫描安装目录。",
                ),
            );
        }
    }
    fn resize_grip(&self, ctx: &egui::Context, ui: &mut Ui) {
        if ctx.input(|i| i.viewport().maximized == Some(true))
            || self.dialog.is_some()
            || self.open_connection
            || self.rail_overlay
            || self.detail_overlay
        {
            return;
        }
        let pos = ctx.content_rect().right_bottom();
        let rect = egui::Rect::from_min_max(pos - vec2(15., 15.), pos);
        let hit = ui.interact(rect, egui::Id::new("window-resize-grip"), Sense::drag());
        if hit.hovered() || hit.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            let c = Palette::ui(ui).muted;
            for inset in [4., 8.] {
                thin(
                    ui.painter(),
                    pos + vec2(-inset, -2.),
                    pos + vec2(-2., -inset),
                    c,
                );
            }
        }
        if hit.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                egui::ResizeDirection::SouthEast,
            ));
        }
    }
    pub(super) fn workspace(&mut self, ctx: &egui::Context) {
        self.receive();
        let dark = match self.theme {
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
            ThemeChoice::System => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        if self.previous_dark != Some(dark) {
            self.previous_dark = Some(dark);
            palette_style(ctx, dark);
        }
        if self.mutation_pending && ctx.input(|i| i.viewport().close_requested()) {
            self.close_blocked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.chrome(ctx);
        self.rail(ctx);
        self.footer(ctx);
        let p = Palette::new(dark);
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::symmetric(9, 6)),
            )
            .show(ctx, |ui| {
                if self.view == View::Instances && self.cli.is_some() {
                    self.instances(ui, ctx);
                } else if self.cli.is_none()
                    && !matches!(self.view, View::Activity | View::Settings)
                {
                    self.disconnected(ui);
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(9.);
                            match self.view {
                                View::Instances => {}
                                View::Components => self.components_page(ui, ctx),
                                View::Storage => self.storage_page(ui, ctx),
                                View::Activity => self.activity(ui),
                                View::Diagnostics => self.diagnostics_page(ui, ctx),
                                View::Settings => self.settings(ui),
                            }
                        });
                }
                self.resize_grip(ctx, ui);
            });
        let l = self.lang;
        if self.rail_overlay && ctx.content_rect().width() < 920. {
            let reply = egui::Modal::new(egui::Id::new("rail-overlay")).show(ctx, |ui| {
                ui.set_width(204.);
                ui.set_height(285.);
                self.navigate(ui, true);
                if ui.button(l.t("Close", "关闭")).clicked() {
                    self.rail_overlay = false;
                }
            });
            if reply.should_close() {
                self.rail_overlay = false;
            }
        }
        if self.detail_overlay && self.dialog.is_none() && self.view == View::Instances {
            if let Some(row) = self
                .selected
                .as_deref()
                .and_then(|id| self.index.locate(id).map(|(i, _)| &self.rows[i]))
                .cloned()
            {
                let reply = egui::Modal::new(egui::Id::new("detail-overlay")).show(ctx, |ui| {
                    ui.set_width(280.);
                    self.inspector(ui, &row);
                    if ui.button(l.t("Close", "关闭")).clicked() {
                        self.detail_overlay = false;
                    }
                });
                if reply.should_close() {
                    self.detail_overlay = false;
                }
            } else {
                self.detail_overlay = false;
            }
        }
        self.dialogs(ctx);
        if self.auto_refresh
            && !self.open_connection
            && self.job.is_none()
            && self.dialog.is_none()
            && self.updated.is_some()
        {
            let elapsed = self.updated.map(|t| t.elapsed()).unwrap_or_default();
            let period = Duration::from_secs(15);
            if elapsed >= period {
                self.refresh(ctx);
            } else {
                ctx.request_repaint_after(period - elapsed);
            }
        }
    }
}
fn format_bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let units = ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut v = n as f64;
    for (i, unit) in units.into_iter().enumerate() {
        v /= 1024.;
        if v < 1024. || i == units.len() - 1 {
            return format!("{v:.1} {unit}");
        }
    }
    unreachable!()
}
