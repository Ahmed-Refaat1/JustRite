//! Start screen and project manager. Thumbnails are decoded off the UI thread.
use super::*;
use library::{Entry, TEMPLATES};
use std::{sync::mpsc, time::SystemTime};
use uuid::Uuid;

type ThumbKey = (Uuid, SystemTime);
type Thumb = (ThumbKey, Option<egui::ColorImage>);

pub(in crate::studio) struct Home {
    pub(in crate::studio) visible: bool,
    pub(in crate::studio) search_focus: bool,
    query: String,
    tab: &'static str,
    list: bool,
    by_name: bool,
    entries: Vec<Entry>,
    trash: Vec<Entry>,
    earlier: bool,
    pending: Option<Entry>,
    error: Option<String>,
    images: HashMap<&'static str, TextureHandle>,
    previews: HashMap<ThumbKey, Option<TextureHandle>>,
    seen: std::collections::HashSet<ThumbKey>,
    request: mpsc::SyncSender<(ThumbKey, PathBuf)>,
    ready: mpsc::Receiver<Thumb>,
}
impl Home {
    pub(in crate::studio) fn new(root: &Path, ctx: &Context) -> Self {
        let (request, jobs) = mpsc::sync_channel::<(ThumbKey, PathBuf)>(4);
        let (published, ready) = mpsc::sync_channel(2);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut renderer = None;
            for (key, path) in jobs {
                let img = library::preview(&path, renderer.get_or_insert_with(Renderer::new)).ok();
                if published.send((key, img)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        let mut h = Self {
            visible: true,
            search_focus: false,
            query: String::new(),
            tab: "Home",
            list: false,
            by_name: false,
            entries: vec![],
            trash: vec![],
            pending: None,
            error: None,
            earlier: !files::earlier_projects(root).is_empty(),
            images: HashMap::new(),
            previews: HashMap::new(),
            seen: Default::default(),
            request,
            ready,
        };
        if let Err(e) = h.refresh(root) {
            h.error = Some(e.to_string());
        }
        h
    }
    pub(in crate::studio) fn refresh(&mut self, root: &Path) -> Result<()> {
        self.entries = library::entries(root, false)?;
        self.trash = library::entries(root, true)?;
        self.previews
            .retain(|key, _| self.entries.iter().any(|e| *key == (e.id, e.modified)));
        self.error = None;
        Ok(())
    }
    pub(in crate::studio) fn new_title(&self) -> String {
        let mut n = 1;
        let mut label = "Untitled board".to_string();
        while self
            .entries
            .iter()
            .chain(self.trash.iter())
            .any(|p| p.title == label)
        {
            n += 1;
            label = format!("Untitled board {n}");
        }
        label
    }
    pub(in crate::studio) fn escape(&mut self) {
        if self.query.is_empty() {
            self.tab = "Home";
        } else {
            self.query.clear();
        }
    }
    fn choose(&mut self, tab: &'static str) {
        self.tab = tab;
        self.query.clear();
    }
    pub(in crate::studio) fn release_images(&mut self) {
        self.images.clear();
        self.previews.clear();
        self.seen.clear();
        while self.ready.try_recv().is_ok() {}
    }
    fn load_ready(&mut self, ctx: &Context) {
        while let Ok((key, image)) = self.ready.try_recv() {
            if let Some(slot) = self.previews.get_mut(&key) {
                *slot = image
                    .map(|data| ctx.load_texture("project", data, egui::TextureOptions::LINEAR));
            }
        }
    }
    fn thumbnail(&mut self, item: &Entry, root: &Path) -> Option<&TextureHandle> {
        let key = (item.id, item.modified);
        self.seen.insert(key);
        if let std::collections::hash_map::Entry::Vacant(e) = self.previews.entry(key)
            && let Ok(path) = item.path(root)
            && self.request.try_send((key, path)).is_ok()
        {
            e.insert(None);
        }
        self.previews.get(&key)?.as_ref()
    }
}
fn title(ui: &Ui, p: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    ui.painter().text(
        p,
        align,
        text,
        FontId::new(size, egui::FontFamily::Name("strong".into())),
        color,
    );
}
fn fit_picture(ui: &Ui, img: &TextureHandle, area: Rect) {
    let size = img.size_vec2();
    let scale = (area.width() / size.x).min(area.height() / size.y);
    picture(ui, img, Rect::from_center_size(area.center(), size * scale));
}
fn action(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> egui::Response {
    ui.interact(r, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn project_type(kind: &str, dark: bool) -> (&'static str, Color32) {
    match kind {
        "PDF" => (ic::FILE_PDF, rgb(if dark { 0xff998a } else { 0xe34b4d })),
        "Presentation" => (
            ic::PRESENTATION_CHART,
            rgb(if dark { 0xb69aff } else { 0x7d52d6 }),
        ),
        _ => (
            ic::CHALKBOARD_SIMPLE,
            rgb(if dark { 0x8aafff } else { 0x3264ed }),
        ),
    }
}
fn project_button(
    ui: &mut Ui,
    r: Rect,
    glyph: &str,
    hint: &str,
    color: Color32,
    hover: Color32,
    s: Style,
) -> bool {
    let response = action(ui, r, (hint, r.left() as i32, r.top() as i32)).on_hover_text(hint);
    if response.hovered() {
        ui.painter().rect_filled(r, 7, s.over);
    }
    label(
        ui,
        r.center(),
        Align2::CENTER_CENTER,
        glyph,
        18.,
        if response.hovered() { hover } else { color },
    );
    response.clicked()
}
impl Studio {
    fn switch_theme(&mut self, ctx: &Context) {
        let (value, name) = match self.theme {
            ThemePreference::System if self.dark => (ThemePreference::Light, "light"),
            ThemePreference::System | ThemePreference::Light => (ThemePreference::Dark, "dark"),
            ThemePreference::Dark => (ThemePreference::Light, "light"),
        };
        self.theme = value;
        ctx.set_theme(value);
        if let Err(e) = atomic(&self.root.join("theme"), name.as_bytes()) {
            self.notify(e.to_string())
        }
    }

    fn side_menu(&mut self, ui: &mut Ui, s: Style, r: Rect) {
        let w = r.width();
        ui.painter().rect_filled(r, 0, s.sheet);
        ui.painter()
            .vline(r.right(), r.y_range(), Stroke::new(1_f32, s.edge));
        picture(ui, &self.logo, rect(21., 22., 37., 37.));
        title(
            ui,
            pos2(66., 40.),
            Align2::LEFT_CENTER,
            "JustRite",
            22.,
            s.fg,
        );
        if action(ui, rect(13., 12., w - 26., 58.), "logo").clicked() {
            self.home.choose("Home");
        }
        let open = rect(16., 84., w - 32., 43.);
        let response = action(ui, open, "choose file")
            .on_hover_text(super::shortcut("Open a document or board   Ctrl+O").as_ref());
        ui.painter().rect_filled(
            open,
            11,
            if response.hovered() {
                rgb(0x2852d9)
            } else {
                s.solid
            },
        );
        label(
            ui,
            open.left_center() + vec2(15., 0.),
            Align2::LEFT_CENTER,
            ic::FOLDER_OPEN,
            21.,
            Color32::WHITE,
        );
        title(
            ui,
            open.left_center() + vec2(44., 0.),
            Align2::LEFT_CENTER,
            "Open file",
            14.,
            Color32::WHITE,
        );
        if w >= 210. {
            label(
                ui,
                open.right_center() - vec2(13., 0.),
                Align2::RIGHT_CENTER,
                super::shortcut("Ctrl O").as_ref(),
                11.,
                rgb(0xd8e6ff),
            );
        }
        if response.clicked() {
            self.open();
        }
        let step = if self.home.earlier {
            ((r.height() - 214.) / 11.).clamp(31., 46.)
        } else {
            ((r.height() - 214.) / 10.).clamp(34., 46.)
        };
        let top = 148.;
        for (idx, (name, glyph)) in [
            ("Home", ic::HOUSE),
            ("Starred", ic::STAR),
            ("Whiteboards", ic::CHALKBOARD_SIMPLE),
            ("PDFs", ic::FILE_PDF),
            ("Presentations", ic::PRESENTATION_CHART),
            ("Templates", ic::SQUARES_FOUR),
            ("PDF tools", ic::STACK),
            ("Earlier projects", ic::CLOCK_COUNTER_CLOCKWISE),
            ("Trash", ic::TRASH),
            ("Updates", ic::DOWNLOAD_SIMPLE),
            ("Settings", ic::GEAR_SIX),
        ]
        .into_iter()
        .enumerate()
        {
            if idx == 7 && !self.home.earlier {
                continue;
            }
            let y = match idx {
                8 => r.bottom() - step * 3. - 16.,
                9 => r.bottom() - step * 2. - 16.,
                10 => r.bottom() - step - 16.,
                _ => top + step * idx as f32 + if idx >= 5 { 22. } else { 0. },
            };
            if idx == 5 || idx == 8 {
                ui.painter()
                    .hline(21.0..=w - 21., y - 13., Stroke::new(1_f32, s.edge));
            }
            let row = rect(14., y, w - 28., step - 4.);
            let response = action(ui, row, ("nav", idx));
            let selected = self.home.tab == name;
            if selected || response.hovered() {
                ui.painter()
                    .rect_filled(row, 10, if selected { s.over } else { s.canvas });
            }
            let color = if selected { s.accent } else { s.fg };
            label(
                ui,
                row.left_center() + vec2(24., 0.),
                Align2::CENTER_CENTER,
                glyph,
                20.,
                if selected { color } else { s.muted },
            );
            let at = row.left_center() + vec2(46., 0.);
            let sz = if w < 200. { 13. } else { 14. };
            if selected {
                title(ui, at, Align2::LEFT_CENTER, name, sz, color)
            } else {
                label(ui, at, Align2::LEFT_CENTER, name, sz, color)
            }
            if name == "Updates" && self.updater.available() {
                ui.painter()
                    .circle_filled(row.right_center() - vec2(17., 0.), 4.5, s.solid);
            }
            if idx == 8 && !self.home.trash.is_empty() {
                label(
                    ui,
                    row.right_center() - vec2(14., 0.),
                    Align2::RIGHT_CENTER,
                    &self.home.trash.len().to_string(),
                    12.5,
                    s.muted,
                );
            }
            if response.clicked() {
                match name {
                    "PDF tools" | "Settings" | "Earlier projects" | "Updates" => self.show(name),
                    _ => {
                        self.home.choose(name);
                        if let Err(e) = self.home.refresh(&self.root) {
                            self.notify(e.to_string())
                        }
                    }
                }
            }
        }
    }
    fn home_heading(&mut self, ui: &mut Ui, s: Style, r: Rect) {
        title(
            ui,
            r.left_center(),
            Align2::LEFT_CENTER,
            self.home.tab,
            if r.width() < 680. { 24. } else { 28. },
            s.fg,
        );
        let theme = Rect::from_center_size(r.right_center() - vec2(21., 0.), vec2(42., 42.));
        let search = Rect::from_min_max(
            pos2(
                r.right() - 56. - (r.width() * 0.42).min(356.),
                r.center().y - 21.,
            ),
            pos2(r.right() - 56., r.center().y + 21.),
        );
        ui.painter().rect(
            search,
            12,
            s.sheet,
            Stroke::new(1_f32, s.edge),
            StrokeKind::Inside,
        );
        label(
            ui,
            search.left_center() + vec2(21., 0.),
            Align2::CENTER_CENTER,
            ic::MAGNIFYING_GLASS,
            18.,
            s.muted,
        );
        let text_area = rect(
            search.left() + 39.,
            search.top() + 12.,
            search.width() - 92.,
            23.,
        );
        let input = ui.put(
            text_area,
            egui::TextEdit::singleline(&mut self.home.query)
                .id_salt("project-query")
                .font(FontId::proportional(14.))
                .text_color(s.fg)
                .hint_text(if self.home.tab == "Templates" {
                    "Find a template"
                } else {
                    "Search projects"
                })
                .frame(false),
        );
        if self.home.search_focus {
            input.request_focus();
            self.home.search_focus = false;
        }
        if input.has_focus() {
            ui.painter().rect_stroke(
                search,
                12,
                Stroke::new(1.4_f32, s.accent),
                StrokeKind::Inside,
            );
        }
        if self.home.query.is_empty() {
            let key = Rect::from_center_size(search.right_center() - vec2(32., 0.), vec2(45., 21.));
            ui.painter().rect(
                key,
                5,
                s.canvas,
                Stroke::new(1_f32, s.edge),
                StrokeKind::Inside,
            );
            label(
                ui,
                key.center(),
                Align2::CENTER_CENTER,
                super::shortcut("Ctrl K").as_ref(),
                11.,
                s.muted,
            );
        } else if icon(
            ui,
            s,
            Rect::from_center_size(search.right_center() - vec2(21., 0.), Vec2::splat(27.)),
            ic::X,
            "Clear search",
            false,
        ) {
            self.home.query.clear();
        }
        ui.painter().rect(
            theme,
            12,
            s.sheet,
            Stroke::new(1_f32, s.edge),
            StrokeKind::Inside,
        );
        if icon(
            ui,
            s,
            theme.shrink(3.),
            if self.dark { ic::SUN } else { ic::MOON },
            "Switch theme   ·   System mode in Settings",
            false,
        ) {
            self.switch_theme(ui.ctx());
        }
    }
    fn launchers(&mut self, ui: &mut Ui, s: Style, w: f32) {
        let gap = if w > 800. { 18. } else { 12. };
        let cell = (w - gap * 2.) / 3.;
        let height = if cell >= 306. { 156. } else { 134. };
        let (row, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
        for (idx, (name, sub, glyph, src, tint, shade, foreground)) in [
            (
                "New board",
                "Blank canvas",
                ic::PLUS,
                include_str!("../../../desktop/art/board.svg"),
                0x315ff5,
                0x345ee7,
                0xffffff,
            ),
            (
                "Edit PDF",
                "Open a PDF file",
                ic::ARROW_UP_RIGHT,
                include_str!("../../../desktop/art/pdf.svg"),
                0xffe8e3,
                0x482d36,
                0x7f312d,
            ),
            (
                "Edit slides",
                "Open a PPTX file",
                ic::ARROW_UP_RIGHT,
                include_str!("../../../desktop/art/slides.svg"),
                0xebe5ff,
                0x352d59,
                0x49318a,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(
                row.left() + idx as f32 * (cell + gap),
                row.top(),
                cell,
                height,
            );
            let response = action(ui, r, ("launch", name));
            let fg = if self.dark && idx != 0 {
                rgb(if idx == 1 { 0xffd6cb } else { 0xe5daff })
            } else {
                rgb(foreground)
            };
            let bg = rgb(if self.dark { shade } else { tint });
            ui.painter().rect_filled(r, 18, bg);
            if response.hovered() {
                ui.painter()
                    .rect_stroke(r, 18, Stroke::new(2_f32, s.accent), StrokeKind::Inside);
            }
            let small = cell < 306.;
            let left = if small { 15. } else { 21. };
            let glyphbox = rect(r.left() + left, r.top() + left, 32., 32.);
            ui.painter().circle_filled(
                glyphbox.center(),
                16.,
                Color32::from_white_alpha(if idx == 0 || self.dark { 42 } else { 190 }),
            );
            label(ui, glyphbox.center(), Align2::CENTER_CENTER, glyph, 19., fg);
            if !self.home.images.contains_key(name)
                && let Ok(pix) = self.renderer.raster(src, 450, 370)
            {
                let img = egui::ColorImage::from_rgba_premultiplied([450, 370], pix.data());
                self.home.images.insert(
                    name,
                    ui.ctx()
                        .load_texture(name, img, egui::TextureOptions::LINEAR),
                );
            }
            if let Some(img) = self.home.images.get(name) {
                let size = if small {
                    vec2((cell * 0.6).min(126.), 82.)
                } else {
                    vec2((cell - 163.).min(180.), 148.)
                };
                let off = if small { 1. } else { 6. };
                fit_picture(
                    ui,
                    img,
                    rect(r.right() - size.x - off, r.top() + 2., size.x, size.y),
                );
            }
            let t = pos2(r.left() + left, r.bottom() - if small { 42. } else { 53. });
            title(
                ui,
                t,
                Align2::LEFT_CENTER,
                name,
                if small { 16. } else { 19. },
                fg,
            );
            label(
                ui,
                t + vec2(0., if small { 23. } else { 26. }),
                Align2::LEFT_CENTER,
                sub,
                if small { 12. } else { 13. },
                fg.gamma_multiply(0.82),
            );
            if response.clicked() {
                if idx == 0 {
                    self.load(None)
                } else {
                    let (format, extension) = if idx == 1 {
                        ("PDF", "pdf")
                    } else {
                        ("PowerPoint", "pptx")
                    };
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(format, &[extension])
                        .pick_file()
                    {
                        self.load(Some(path));
                    }
                }
            }
        }
    }

    fn section_heading(ui: &mut Ui, s: Style, w: f32, text: &str) -> Rect {
        let (r, _) = ui.allocate_exact_size(vec2(w, 38.), Sense::hover());
        title(ui, r.left_center(), Align2::LEFT_CENTER, text, 19., s.fg);
        ui.add_space(12.);
        r
    }
    fn templates(&mut self, ui: &mut Ui, s: Style, w: f32, compact: bool) {
        let cols = if w >= 790. { 3 } else { 2 };
        let gap = 16.;
        let cell = (w - gap * (cols - 1) as f32) / cols as f32;
        let query = self.home.query.to_lowercase();
        let data: Vec<_> = TEMPLATES
            .into_iter()
            .filter(|(_, name)| name.to_lowercase().contains(&query))
            .take(if compact { cols } else { 5 })
            .collect();
        if data.is_empty() {
            self.empty(ui, s, w, "No matching templates", false);
            return;
        }
        for group in data.chunks(cols) {
            let (row, _) = ui.allocate_exact_size(vec2(w, 203.), Sense::hover());
            for (k, &(id, name)) in group.iter().enumerate() {
                let r = rect(
                    row.left() + k as f32 * (cell + gap),
                    row.top(),
                    cell,
                    row.height(),
                );
                let response = action(ui, r, id);
                card(ui, r, s);
                let tile = rect(
                    r.left() + 1.,
                    r.top() + 1.,
                    r.width() - 2.,
                    r.height() - 53.,
                );
                let tint = match id {
                    "architecture" => 0xedf3ff,
                    "brainstorm" => 0xfff6e2,
                    "wireframe" => 0xdef8f2,
                    "retro" => 0xffeef4,
                    _ => 0xf2eeff,
                };
                ui.painter().rect_filled(
                    tile,
                    egui::CornerRadius {
                        nw: 12,
                        ne: 12,
                        sw: 0,
                        se: 0,
                    },
                    rgb(tint),
                );
                let dy = 13.;
                for ix in 1..(tile.width() / dy) as i32 {
                    for iy in 1..(tile.height() / dy) as i32 {
                        ui.painter().circle_filled(
                            tile.min + vec2(ix as f32, iy as f32) * dy,
                            0.9,
                            Color32::from_black_alpha(17),
                        );
                    }
                }
                if !self.home.images.contains_key(id)
                    && let Ok(data) = library::board_preview(&drawing::template(id), &self.renderer)
                {
                    self.home.images.insert(
                        id,
                        ui.ctx()
                            .load_texture(id, data, egui::TextureOptions::LINEAR),
                    );
                }
                if let Some(tex) = self.home.images.get(id) {
                    fit_picture(ui, tex, tile.shrink(9.));
                }
                let at = r.left_bottom() + vec2(17., -26.);
                title(ui, at, Align2::LEFT_CENTER, name, 14.5, s.fg);
                label(
                    ui,
                    r.right_bottom() - vec2(24., 26.),
                    Align2::CENTER_CENTER,
                    ic::ARROW_UP_RIGHT,
                    17.,
                    s.accent,
                );
                if response.hovered() {
                    ui.painter().rect_stroke(
                        r,
                        13,
                        Stroke::new(1.5_f32, s.accent),
                        StrokeKind::Inside,
                    );
                }
                if response.clicked() {
                    self.template(id, name);
                }
            }
            ui.add_space(gap);
        }
    }
    fn empty(&mut self, ui: &mut Ui, s: Style, w: f32, caption: &str, import: bool) {
        let (r, _) = ui.allocate_exact_size(vec2(w, 108.), Sense::hover());
        let pressed = import.then(|| action(ui, r, "drop target"));
        let highlight = pressed.as_ref().is_some_and(|v| v.hovered())
            || ui.input(|i| !i.raw.hovered_files.is_empty());
        ui.painter().rect(
            r,
            14,
            if highlight { s.over } else { s.sheet },
            Stroke::new(1_f32, if highlight { s.accent } else { s.edge }),
            StrokeKind::Inside,
        );
        if import {
            let x = r.center().x - 177.;
            ui.painter()
                .circle_filled(pos2(x, r.center().y), 24., s.over);
            label(
                ui,
                pos2(x, r.center().y),
                Align2::CENTER_CENTER,
                ic::TRAY_ARROW_DOWN,
                24.,
                s.accent,
            );
            title(
                ui,
                pos2(x + 42., r.center().y - 11.),
                Align2::LEFT_CENTER,
                caption,
                15.,
                s.fg,
            );
            label(
                ui,
                pos2(x + 42., r.center().y + 13.),
                Align2::LEFT_CENTER,
                "PDF, PowerPoint, JustRite and Excalidraw files",
                13.,
                s.muted,
            );
            if pressed.is_some_and(|v| v.clicked()) {
                self.open()
            }
        } else {
            label(ui, r.center(), Align2::CENTER_CENTER, caption, 15., s.muted);
        }
    }

    fn project_tile(&mut self, ui: &mut Ui, s: Style, r: Rect, item: &Entry, list: bool) {
        let (glyph, color) = project_type(item.kind, self.dark);
        let body = if list {
            r.with_max_x(r.right() - 90.)
        } else {
            r
        };
        let left = if list {
            r.left_center() + vec2(53., 0.)
        } else {
            r.left_bottom() + vec2(48., -34.)
        };
        let buttons = pos2(r.right() - 24., left.y);
        let controls = Rect::from_center_size(buttons - vec2(17., 0.), vec2(78., 44.));
        let clickable = if list {
            body
        } else {
            body.with_max_y(body.bottom() - 65.)
        };
        let open = action(ui, clickable, ("item", item.id));
        let info = if list {
            None
        } else {
            Some(action(
                ui,
                Rect::from_min_max(
                    pos2(r.left(), clickable.bottom()),
                    pos2(controls.left(), r.bottom()),
                ),
                ("detail", item.id),
            ))
        };
        let hover = open.hovered() || info.as_ref().is_some_and(|v| v.hovered());
        if list {
            ui.painter().rect(
                r,
                11,
                if hover { s.over } else { s.sheet },
                Stroke::new(1_f32, s.edge),
                StrokeKind::Inside,
            );
        } else {
            card(ui, r, s);
            let area = clickable.shrink(1.);
            let bg = if item.kind == "Board" {
                0xf7f9fd
            } else if item.kind == "PDF" {
                0xf8eceb
            } else {
                0xeeebfa
            };
            ui.painter().rect_filled(
                area,
                egui::CornerRadius {
                    nw: 12,
                    ne: 12,
                    sw: 0,
                    se: 0,
                },
                rgb(bg),
            );
            if let Some(tex) = self.home.thumbnail(item, &self.root) {
                fit_picture(ui, tex, area.shrink(9.));
            } else {
                label(ui, area.center(), Align2::CENTER_CENTER, glyph, 36., color);
            }
            if hover {
                ui.painter()
                    .rect_stroke(r, 13, Stroke::new(1.5_f32, s.accent), StrokeKind::Inside);
            }
        }
        label(
            ui,
            left - vec2(23., 0.),
            Align2::CENTER_CENTER,
            glyph,
            22.,
            color,
        );
        let max = (controls.left() - left.x - 6.).max(54.);
        let writer = ui
            .painter()
            .with_clip_rect(Rect::from_min_size(left - vec2(0., 25.), vec2(max, 50.)));
        let mut job = egui::text::LayoutJob::simple_singleline(
            item.title.clone(),
            FontId::new(14., egui::FontFamily::Name("strong".into())),
            s.fg,
        );
        job.wrap.max_width = max;
        job.wrap.max_rows = 1;
        job.wrap.overflow_character = Some('…');
        job.wrap.break_anywhere = true;
        let text = writer.layout_job(job);
        writer.galley(left - vec2(0., 19.), text, s.fg);
        let detail = format!("{}   ·   {}", item.kind, item.age());
        writer.text(
            left + vec2(0., 11.),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(12.),
            s.muted,
        );
        let b1 = Rect::from_center_size(buttons - vec2(34., 0.), Vec2::splat(30.));
        let b2 = Rect::from_center_size(buttons, Vec2::splat(30.));
        if item.trashed {
            let restore = project_button(
                ui,
                b1,
                ic::ARROW_COUNTER_CLOCKWISE,
                "Restore project",
                s.accent,
                s.accent,
                s,
            );
            if restore || open.clicked() {
                self.update_library(item.move_to(&self.root, false), "Project restored");
            }
        } else {
            let star = if item.starred { rgb(0xf2a516) } else { s.muted };
            if project_button(
                ui,
                b1,
                ic::STAR,
                if item.starred {
                    "Remove from Starred"
                } else {
                    "Add to Starred"
                },
                star,
                rgb(0xf2a516),
                s,
            ) {
                self.update_library(
                    item.toggle_star(&self.root),
                    if item.starred {
                        "Removed from Starred"
                    } else {
                        "Added to Starred"
                    },
                );
            }
            if open.clicked() || info.is_some_and(|v| v.clicked()) {
                match item.path(&self.root) {
                    Ok(path) => self.load(Some(path)),
                    Err(e) => self.notify(e.to_string()),
                }
            }
        }
        let remove = if item.trashed {
            "Delete permanently"
        } else {
            "Move to Trash"
        };
        if project_button(ui, b2, ic::TRASH, remove, s.muted, rgb(0xf1525a), s) {
            self.home.pending = Some(item.clone());
            self.show(remove);
        }
    }
    fn update_library(&mut self, result: Result<()>, msg: &str) {
        let refresh = self.home.refresh(&self.root);
        match result.and(refresh) {
            Ok(()) => self.notify(msg),
            Err(e) => self.notify(format!("{e:#}")),
        }
    }
    pub(super) fn trash_confirmation(&mut self, ui: &mut Ui) -> bool {
        let Some(item) = self.home.pending.clone() else {
            return true;
        };
        ui.label(
            egui::RichText::new(clip_name(&item.title, 68))
                .size(17.)
                .strong(),
        );
        ui.label(if item.trashed{"This permanently deletes the local project and all of its annotations. This cannot be undone."}
            else{"You can restore this project and all of its annotations from Trash."});
        ui.label("Source files and exported copies stay on disk.");
        ui.add_space(8.);
        let mut done = false;
        ui.horizontal(|ui| {
            if ui
                .add_sized([114., 36.], egui::Button::new("Cancel"))
                .clicked()
            {
                done = true;
            }
            let text = if item.trashed {
                "Delete permanently"
            } else {
                "Move to Trash"
            };
            let confirm = egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
                .fill(rgb(0xc53248));
            if ui.add_sized([188., 36.], confirm).clicked() {
                if item.trashed {
                    self.update_library(item.erase(&self.root), "Project permanently deleted");
                } else {
                    self.update_library(item.move_to(&self.root, true), "Project moved to Trash");
                }
                done = true;
            }
        });
        if done {
            self.home.pending = None;
        }
        done
    }
    fn project_list(&mut self, ui: &mut Ui, s: Style, w: f32) {
        let trash = self.home.tab == "Trash";
        let query = self.home.query.trim().to_lowercase();
        let items = if trash {
            &self.home.trash
        } else {
            &self.home.entries
        };
        let mut data: Vec<_> = items
            .iter()
            .filter(|p| {
                let tab = match self.home.tab {
                    "Starred" => p.starred,
                    "Whiteboards" => p.kind == "Board",
                    "PDFs" => p.kind == "PDF",
                    "Presentations" => p.kind == "Presentation",
                    _ => true,
                };
                tab && (p.title.to_lowercase().contains(&query)
                    || p.kind.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        let heading = if !query.is_empty() {
            "Search results"
        } else if trash {
            "Deleted projects"
        } else if self.home.tab == "Home" && !self.home.by_name {
            "Recent projects"
        } else {
            "Projects"
        };
        let r = Self::section_heading(ui, s, w, heading);
        if data.is_empty() {
            if !query.is_empty() {
                self.empty(ui, s, w, "No projects match your search", false)
            } else if trash {
                self.empty(ui, s, w, "Trash is empty", false)
            } else if self.home.tab == "Starred" {
                self.empty(ui, s, w, "Star a project to see it here", false)
            } else {
                self.empty(ui, s, w, "Drop a file here or click to browse", true)
            }
            return;
        }
        let list = trash || self.home.list;
        let right = if trash { r.right() } else { r.right() - 90. };
        let sort = Rect::from_center_size(pos2(right - 55., r.center().y), vec2(110., 32.));
        let order = action(ui, sort, "sort library").on_hover_text("Sort by name or last edit");
        if order.hovered() {
            ui.painter().rect_filled(sort, 7, s.over);
        }
        label(
            ui,
            sort.left_center() + vec2(13., 0.),
            Align2::CENTER_CENTER,
            ic::SORT_ASCENDING,
            17.,
            s.muted,
        );
        label(
            ui,
            sort.left_center() + vec2(29., 0.),
            Align2::LEFT_CENTER,
            if self.home.by_name {
                "Name A–Z"
            } else {
                "Last edited"
            },
            12.5,
            s.muted,
        );
        if order.clicked() {
            self.home.by_name = !self.home.by_name;
        }
        if self.home.by_name {
            data.sort_by_cached_key(|p| p.title.to_lowercase())
        }
        if !trash {
            let group = rect(r.right() - 76., r.top(), 76., 36.);
            ui.painter().rect(
                group,
                10,
                s.sheet,
                Stroke::new(1_f32, s.edge),
                StrokeKind::Inside,
            );
            for (k, (glyph, hint)) in [(ic::GRID_FOUR, "Grid view"), (ic::ROWS, "List view")]
                .into_iter()
                .enumerate()
            {
                let b = rect(
                    group.left() + 4. + k as f32 * 35.,
                    group.top() + 3.,
                    33.,
                    30.,
                );
                if (k == 1) == list {
                    ui.painter().rect_filled(b, 7, s.over);
                }
                if project_button(
                    ui,
                    b,
                    glyph,
                    hint,
                    if (k == 1) == list { s.accent } else { s.muted },
                    s.accent,
                    s,
                ) {
                    self.home.list = k == 1;
                }
            }
        }
        let cols = if list {
            1
        } else if w > 1240. {
            4
        } else if w >= 790. {
            3
        } else {
            2
        };
        let gap = 16.;
        let cell = (w - gap * (cols - 1) as f32) / cols as f32;
        let h = if list { 68. } else { 213. };
        for chunk in data.chunks(cols) {
            let (row, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            if ui.is_rect_visible(row) {
                for (k, item) in chunk.iter().enumerate() {
                    let r = rect(row.left() + k as f32 * (cell + gap), row.top(), cell, h);
                    self.project_tile(ui, s, r, item, list);
                }
            }
            ui.add_space(if list { 9. } else { 18. });
        }
    }
    fn template_section(&mut self, ui: &mut Ui, s: Style, w: f32) {
        let r = Self::section_heading(ui, s, w, "Start with a template");
        let link = Rect::from_center_size(r.right_center() - vec2(62., 0.), vec2(124., 36.));
        let click = action(ui, link, "all templates");
        if click.hovered() {
            ui.painter().rect_filled(link, 9, s.over);
        }
        title(
            ui,
            link.left_center() + vec2(10., 0.),
            Align2::LEFT_CENTER,
            "All templates",
            13.,
            s.accent,
        );
        label(
            ui,
            link.right_center() - vec2(11., 0.),
            Align2::CENTER_CENTER,
            ic::ARROW_RIGHT,
            16.,
            s.accent,
        );
        if click.clicked() {
            self.home.choose("Templates");
        }
        self.templates(ui, s, w, true)
    }

    pub(super) fn home_screen(&mut self, ui: &mut Ui, s: Style) {
        let all = ui.max_rect();
        let width = if all.width() >= 1090. { 219. } else { 187. };
        let pad = if all.width() >= 1120. { 36. } else { 20. };
        self.home.seen.clear();
        self.home.load_ready(ui.ctx());
        self.side_menu(ui, s, rect(0., 0., width, all.height()));
        let main = rect(
            width + pad,
            0.,
            all.width() - width - 2. * pad,
            all.height(),
        );
        self.home_heading(ui, s, rect(main.left(), 0., main.width(), 91.));
        let scroll = Rect::from_min_max(main.min + vec2(0., 92.), main.max + vec2(pad - 6., 0.));
        let tab = self.home.tab;
        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll), |u| {
            egui::ScrollArea::vertical()
                .id_salt(("projects", tab, self.home.query.as_str()))
                .auto_shrink([false, false])
                .show(u, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let w = main.width();
                    ui.add_space(5.);
                    let searching = !self.home.query.is_empty();
                    if tab == "Home" && !searching {
                        self.launchers(ui, s, w);
                        ui.add_space(27.);
                    }
                    if let Some(reason) = &self.home.error {
                        ui.label(reason);
                    }
                    if tab == "Templates" {
                        self.templates(ui, s, w, false);
                    } else {
                        let starter = tab == "Home" && !searching && self.home.entries.is_empty();
                        if starter {
                            self.template_section(ui, s, w);
                            ui.add_space(8.);
                        }
                        self.project_list(ui, s, w);
                        if tab == "Home" && !searching && !starter {
                            ui.add_space(9.);
                            self.template_section(ui, s, w);
                        }
                    }
                    ui.add_space(30.);
                });
        });
        self.home.previews.retain(|k, _| self.home.seen.contains(k));
        if !self.home.visible {
            self.home.release_images();
        }
    }
}
