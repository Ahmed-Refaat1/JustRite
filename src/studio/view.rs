mod document;
pub(super) use document::DocumentView;
mod home;
mod ink;
use super::*;
use drawing::{PALETTE, display};
use egui::{Align2, CursorIcon, Event, FontId, PointerButton, Sense, Stroke, StrokeKind, Ui};
use egui_phosphor::regular as ic;
pub(super) use home::Home;
pub(super) use ink::Ink;
use shapes::{GROUPS, LIBRARY};

#[derive(Copy, Clone)]
struct Style {
    fg: Color32,
    muted: Color32,
    sheet: Color32,
    canvas: Color32,
    edge: Color32,
    over: Color32,
    accent: Color32,
    grid: Color32,
    solid: Color32,
}
fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn style(d: bool) -> Style {
    let c = |l, b| rgb(if d { b } else { l });
    Style {
        fg: c(0x182541, 0xebeffc),
        muted: c(0x65738c, 0xa0afc9),
        sheet: c(0xffffff, 0x1b2436),
        canvas: c(0xf7f9fd, 0x101725),
        edge: c(0xdde3ef, 0x303c54),
        over: c(0xebf1ff, 0x293e66),
        accent: c(0x285ceb, 0x97b7ff),
        grid: c(0xd1d9e9, 0x2a374f),
        solid: c(0x2c61ec, 0x3b6df2),
    }
}
pub(super) fn set_styles(ctx: &Context) {
    ctx.all_styles_mut(|base| {
        let v = &mut base.visuals;
        let s = style(v.dark_mode);
        v.window_fill = s.sheet;
        v.window_stroke = Stroke::new(1_f32, s.edge);
        v.window_corner_radius = egui::CornerRadius::same(16);
        v.extreme_bg_color = s.canvas;
        v.faint_bg_color = s.canvas;
        v.widgets.noninteractive.fg_stroke.color = s.fg;
        v.widgets.noninteractive.bg_stroke.color = s.edge;
        for widget in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(8);
            widget.bg_stroke = Stroke::new(1_f32, s.edge);
            widget.weak_bg_fill = s.over;
            widget.bg_fill = s.over;
            widget.fg_stroke.color = s.fg;
        }
        v.widgets.inactive.weak_bg_fill = s.canvas;
        v.widgets.hovered.bg_stroke.color = s.accent;
        v.widgets.active.bg_stroke.color = s.accent;
        v.selection.bg_fill = if v.dark_mode {
            rgb(0x294f98)
        } else {
            rgb(0xc4d6ff)
        };
        v.selection.stroke.color = s.accent;
        base.spacing.button_padding = vec2(8., 5.);
        base.spacing.interact_size.y = 25.;
    });
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn label(ui: &Ui, at: Pos2, align: Align2, text: &str, size: f32, c: Color32) {
    ui.painter()
        .text(at, align, text, FontId::proportional(size), c);
}
fn card(ui: &Ui, r: Rect, s: Style) {
    for (n, a) in [(5, 4), (3, 5), (1, 8)] {
        ui.painter().rect_filled(
            r.expand(n as f32).translate(vec2(0., 2.)),
            14,
            Color32::from_black_alpha(a),
        );
    }
    ui.painter().rect(
        r,
        13,
        s.sheet,
        Stroke::new(1.0_f32, s.edge),
        StrokeKind::Inside,
    );
}
fn shortcut(hint: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(target_os = "macos") && hint.contains("Ctrl") {
        hint.replace("Ctrl", "Cmd").into()
    } else {
        hint.into()
    }
}
fn tap(ui: &mut Ui, r: Rect, help: &str) -> egui::Response {
    ui.interact(
        r,
        ui.make_persistent_id((help, r.min.x as i32, r.min.y as i32)),
        Sense::click(),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .on_hover_text(shortcut(help).as_ref())
}
fn icon(ui: &mut Ui, s: Style, r: Rect, text: &str, hint: &str, active: bool) -> bool {
    let b = tap(ui, r, hint);
    if active || b.hovered() {
        ui.painter()
            .rect_filled(r, 8, if active { s.solid } else { s.over });
    }
    label(
        ui,
        r.center(),
        Align2::CENTER_CENTER,
        text,
        20.,
        if active { Color32::WHITE } else { s.fg },
    );
    b.clicked()
}
fn button(ui: &mut Ui, s: Style, r: Rect, glyph: &str, name: &str, primary: bool) -> bool {
    let btn = tap(ui, r, name);
    ui.painter().rect(
        r,
        9,
        if primary {
            s.solid
        } else if btn.hovered() {
            s.over
        } else {
            s.sheet
        },
        Stroke::new(1.0_f32, if primary { s.solid } else { s.edge }),
        StrokeKind::Inside,
    );
    let c = if primary { Color32::WHITE } else { s.fg };
    label(
        ui,
        r.left_center() + vec2(18., 0.),
        Align2::CENTER_CENTER,
        glyph,
        18.,
        c,
    );
    label(
        ui,
        r.left_center() + vec2(33., 0.),
        Align2::LEFT_CENTER,
        name,
        13.5,
        c,
    );
    btn.clicked()
}
fn picture(ui: &Ui, texture: &TextureHandle, r: Rect) {
    ui.painter().image(
        texture.id(),
        r,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}
fn clip_name(name: &str, n: usize) -> String {
    if name.chars().count() <= n {
        name.into()
    } else {
        format!("{}…", name.chars().take(n).collect::<String>())
    }
}
impl Studio {
    pub(super) fn view(&mut self, ctx: &Context) {
        let s = style(self.dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(s.canvas))
            .show(ctx, |ui| {
                let all = ui.max_rect();
                if !self.panel.is_empty() {
                    ui.disable();
                }
                if self.home.visible {
                    self.home_screen(ui, s);
                    self.toast(ui, s, all);
                    return;
                }
                if self.doc.show.is_some() {
                    self.slideshow(ui, all);
                    self.toast(ui, s, all);
                    return;
                }
                let side = if self.sidebar && !self.full && !self.file.board() && !self.doc.shapes {
                    if all.width() >= 1010. { 212. } else { 167. }
                } else if self.sidebar && !self.full {
                    if all.width() > 1050. { 268. } else { 218. }
                } else {
                    0.
                };
                let c = Rect::from_min_max(
                    all.min + vec2(side, if self.full { 0. } else { 64. }),
                    all.max,
                );
                let n = 15;
                let step = ((c.width() - 34.) / n as f32).clamp(30., 43.);
                let rack = Rect::from_center_size(
                    pos2(c.center().x, c.top() + 45.),
                    vec2(n as f32 * step + 14., 52.),
                );
                let paint = Rect::from_center_size(
                    pos2(
                        c.center().x,
                        c.bottom() - if c.width() < 788. { 99. } else { 43. },
                    ),
                    vec2(378., 46.),
                );
                let zoom = rect(c.left() + 17., c.bottom() - 65., 149., 45.);
                let nav = rect(c.right() - 188., c.bottom() - 65., 171., 45.);
                let bars = if self.full {
                    vec![rect(all.right() - 125., 10., 114., 34.)]
                } else {
                    vec![rack, paint, zoom, nav]
                };
                self.canvas(ui, s, c, &bars);
                if !self.full {
                    self.header(ui, s, all.width());
                    if self.home.visible || self.full {
                        return;
                    }
                    if side > 0. {
                        let r = rect(all.left(), all.top() + 64., side, all.height() - 64.);
                        if self.file.board() {
                            self.library(ui, s, r);
                        } else {
                            self.document_sidebar(ui, s, r);
                        }
                    }
                    card(ui, rack, s);
                    let tools = [
                        ("Select", ic::CURSOR, "V"),
                        ("Pan", ic::HAND_PALM, "H"),
                        ("Pencil", ic::PENCIL_SIMPLE, "P"),
                        ("Highlight", ic::HIGHLIGHTER, "M"),
                        ("Erase", ic::ERASER, "E"),
                        ("Rectangle", ic::SQUARE, "R"),
                        ("Ellipse", ic::CIRCLE, "O"),
                        ("Arrow", ic::ARROW_UP_RIGHT, "A"),
                        ("Text", ic::TEXT_T, "T"),
                        ("Note", ic::NOTE, "S"),
                        ("Line", ic::LINE_SEGMENT, "L"),
                        ("Elbow", ic::ARROW_ELBOW_DOWN_RIGHT, ""),
                        ("Image", ic::IMAGE, ""),
                        ("Dashed", ic::LINE_SEGMENTS, ""),
                        ("Decision", ic::DIAMOND, ""),
                    ];
                    for (k, (name, glyph, key)) in tools.into_iter().enumerate() {
                        let r = Rect::from_center_size(
                            pos2(rack.left() + 7. + step * (k as f32 + 0.5), rack.center().y),
                            vec2(step - 4., 38.),
                        );
                        if icon(
                            ui,
                            s,
                            r,
                            glyph,
                            &format!("{name}   {key}"),
                            self.tool == name,
                        ) {
                            self.choose(name)
                        }
                    }
                    self.styles(ui, s, paint);
                    self.controls(ui, s, zoom, nav);
                } else if button(ui, s, bars[0], ic::ARROWS_IN, "Exit focus", false) {
                    self.full = false;
                    self.fit = true;
                }
                self.toast(ui, s, c);
            });
        self.window(ctx);
    }
    fn toast(&mut self, ui: &mut Ui, s: Style, c: Rect) {
        let ctx = ui.ctx();
        if let Some((msg, when)) = &self.status {
            if when.elapsed() < Duration::from_secs(5) {
                let m = clip_name(msg, 100);
                let r = Rect::from_center_size(
                    pos2(c.center().x, c.bottom() - 104.),
                    vec2(
                        (m.chars().count() as f32 * 7.7 + 34.).min(c.width() - 24.),
                        36.,
                    ),
                );
                ui.painter().rect_filled(r, 10, s.fg);
                label(ui, r.center(), Align2::CENTER_CENTER, &m, 13., s.sheet);
                ctx.request_repaint_after(Duration::from_millis(500));
            } else {
                self.status = None;
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, s: Style, w: f32) {
        let small = w < 1010.;
        ui.painter().rect_filled(rect(0., 0., w, 63.), 0, s.sheet);
        ui.painter()
            .hline(0.0..=w, 63., Stroke::new(1.0_f32, s.edge));
        picture(ui, &self.logo, rect(17., 14., 36., 36.));
        label(
            ui,
            pos2(58., 31.),
            Align2::LEFT_CENTER,
            "JustRite",
            19.,
            s.fg,
        );
        if tap(ui, rect(10., 9., 128., 46.), "Home   Ctrl+W").clicked() {
            self.go_home()
        }
        ui.painter()
            .vline(148., 18.0..=45., Stroke::new(1.0_f32, s.edge));
        if icon(
            ui,
            s,
            rect(159., 14., 36., 36.),
            ic::SIDEBAR_SIMPLE,
            if self.file.board() {
                "Toggle shapes"
            } else {
                "Toggle thumbnails and shapes"
            },
            false,
        ) {
            self.sidebar = !self.sidebar;
            self.fit = true;
        }
        let doc = !self.file.board();
        let compact = w < 1080.;
        let x = w - if doc {
            if compact { 452. } else { 680. }
        } else if small {
            394.
        } else {
            560.
        };
        let title = clip_name(
            &self.file.project.title,
            (((x - 215.) / 8.5).max(7.)) as usize,
        );
        label(ui, pos2(207., 23.), Align2::LEFT_CENTER, &title, 15., s.fg);
        let state = if self.dirty.is_some() {
            "Saving…"
        } else if self.file.dir.exists() {
            "Saved locally"
        } else {
            "Local draft"
        };
        let kind = match self.file.project.kind.as_str() {
            "pdf" => "PDF",
            "pptx" => "PowerPoint",
            _ => "Whiteboard",
        };
        label(
            ui,
            pos2(207., 43.),
            Align2::LEFT_CENTER,
            &format!("{kind}  ·  {state}"),
            11.5,
            s.muted,
        );
        if tap(
            ui,
            rect(203., 9., (x - 204.).max(20.), 44.),
            "Rename local draft",
        )
        .clicked()
        {
            self.show("Rename")
        }
        if icon(
            ui,
            s,
            rect(x, 14., 36., 36.),
            ic::ARROW_COUNTER_CLOCKWISE,
            "Undo   Ctrl+Z",
            false,
        ) {
            self.undo(false)
        }
        if icon(
            ui,
            s,
            rect(x + 38., 14., 36., 36.),
            ic::ARROW_CLOCKWISE,
            "Redo   Ctrl+Y",
            false,
        ) {
            self.undo(true)
        }
        if doc {
            let ctx = ui.ctx().clone();
            if icon(
                ui,
                s,
                rect(x + 80., 14., 36., 36.),
                ic::FOLDER_OPEN,
                "Open   Ctrl+O",
                false,
            ) {
                self.open();
            }
            let edit = if compact {
                icon(
                    ui,
                    s,
                    rect(x + 120., 14., 36., 36.),
                    ic::TEXT_AA,
                    "Edit text   Ctrl+E",
                    false,
                )
            } else {
                button(
                    ui,
                    s,
                    rect(x + 122., 14., 104., 36.),
                    ic::TEXT_AA,
                    "Edit text",
                    false,
                )
            };
            if edit {
                self.edit_text();
            }
            let play = if compact {
                icon(
                    ui,
                    s,
                    rect(x + 160., 14., 36., 36.),
                    ic::PLAY,
                    "Present   Shift+F5",
                    false,
                )
            } else {
                button(
                    ui,
                    s,
                    rect(x + 235., 14., 101., 36.),
                    ic::PLAY,
                    "Present",
                    false,
                )
            };
            if play {
                self.present(&ctx, false);
            }
            let tools = if compact {
                icon(
                    ui,
                    s,
                    rect(x + 200., 14., 36., 36.),
                    ic::FILE_PDF,
                    "PDF tools",
                    false,
                )
            } else {
                button(
                    ui,
                    s,
                    rect(x + 345., 14., 108., 36.),
                    ic::FILE_PDF,
                    "PDF tools",
                    false,
                )
            };
            if tools {
                self.show("PDF tools");
            }
            if icon(
                ui,
                s,
                rect(w - 207., 14., 36., 36.),
                ic::HOUSE,
                "Home   Ctrl+W",
                false,
            ) {
                self.go_home();
            }
        } else {
            if icon(
                ui,
                s,
                rect(x + 84., 14., 36., 36.),
                ic::PLUS,
                "New board   Ctrl+N",
                false,
            ) {
                self.load(None)
            }
            if small {
                if icon(
                    ui,
                    s,
                    rect(x + 126., 14., 36., 36.),
                    ic::FOLDER_OPEN,
                    "Open   Ctrl+O",
                    false,
                ) {
                    self.open()
                }
                if icon(
                    ui,
                    s,
                    rect(x + 166., 14., 36., 36.),
                    ic::FILE_PDF,
                    "PDF tools",
                    false,
                ) {
                    self.show("PDF tools")
                }
            } else {
                if button(
                    ui,
                    s,
                    rect(x + 126., 14., 86., 36.),
                    ic::FOLDER_OPEN,
                    "Open",
                    false,
                ) {
                    self.open()
                }
                if button(
                    ui,
                    s,
                    rect(x + 222., 14., 108., 36.),
                    ic::FILE_PDF,
                    "PDF tools",
                    false,
                ) {
                    self.show("PDF tools")
                }
                if icon(
                    ui,
                    s,
                    rect(w - 207., 14., 36., 36.),
                    ic::HOUSE,
                    "Home   Ctrl+W",
                    false,
                ) {
                    self.go_home()
                }
            }
        }
        if icon(
            ui,
            s,
            rect(w - 166., 14., 36., 36.),
            ic::GEAR_SIX,
            "Settings and theme",
            false,
        ) {
            self.show("Settings")
        }
        if button(
            ui,
            s,
            rect(w - 119., 13., 102., 38.),
            ic::FILE_ARROW_DOWN,
            "Save as",
            true,
        ) {
            self.show("Save as")
        }
    }

    fn library(&mut self, ui: &mut Ui, s: Style, r: Rect) {
        let w = r.width();
        let y = r.top();
        ui.painter().rect_filled(r, 0, s.sheet);
        ui.painter()
            .vline(r.right(), r.y_range(), Stroke::new(1.0_f32, s.edge));
        label(
            ui,
            pos2(19., y + 29.),
            Align2::LEFT_CENTER,
            "Shapes",
            19.,
            s.fg,
        );
        label(
            ui,
            pos2(w - 18., y + 29.),
            Align2::RIGHT_CENTER,
            &format!("{} symbols", LIBRARY.len()),
            12.,
            s.muted,
        );
        let search = rect(15., y + 54., w - 30., 36.);
        ui.painter().rect(
            search,
            8,
            s.canvas,
            Stroke::new(1.0_f32, s.edge),
            StrokeKind::Inside,
        );
        label(
            ui,
            search.left_center() + vec2(17., 0.),
            Align2::CENTER_CENTER,
            ic::MAGNIFYING_GLASS,
            17.,
            s.muted,
        );
        ui.put(
            rect(45., y + 61., w - 75., 24.),
            egui::TextEdit::singleline(&mut self.query)
                .frame(false)
                .hint_text("Find a shape…")
                .font(FontId::proportional(13.5))
                .text_color(s.fg),
        );
        let mut choose = None;
        let query = self.query.to_lowercase();
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect(11., y + 103., w - 22., r.height() - 152.)),
            |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let side = (w - 28.) / 3.;
                        for (g, name) in GROUPS.iter().enumerate() {
                            let matching: Vec<usize> = LIBRARY
                                .iter()
                                .enumerate()
                                .filter(|(_, v)| {
                                    v.group == g
                                        && (v.name.to_lowercase().contains(&query)
                                            || name.to_lowercase().contains(&query))
                                })
                                .map(|(k, _)| k)
                                .collect();
                            if matching.is_empty() {
                                continue;
                            }
                            let expanded = !query.is_empty() || self.category.unwrap_or(0) == g;
                            let (rr, resp) =
                                ui.allocate_exact_size(vec2(w - 23., 34.), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(rr, 7, s.over);
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            label(
                                ui,
                                rr.left_center() + vec2(13., 0.),
                                Align2::CENTER_CENTER,
                                if expanded {
                                    ic::CARET_DOWN
                                } else {
                                    ic::CARET_RIGHT
                                },
                                14.,
                                s.muted,
                            );
                            label(
                                ui,
                                rr.left_center() + vec2(29., 0.),
                                Align2::LEFT_CENTER,
                                name,
                                14.,
                                s.fg,
                            );
                            label(
                                ui,
                                rr.right_center() - vec2(11., 0.),
                                Align2::RIGHT_CENTER,
                                &matching.len().to_string(),
                                12.,
                                s.muted,
                            );
                            if resp.clicked() {
                                self.category = Some(if expanded { 99 } else { g });
                                self.query.clear();
                            }
                            if !expanded {
                                continue;
                            }
                            for row in matching.chunks(3) {
                                let (rr, _) = ui
                                    .allocate_exact_size(vec2(w - 23., side * 0.9), Sense::hover());
                                for (col, &k) in row.iter().enumerate() {
                                    let shape = &LIBRARY[k];
                                    let cell = rect(
                                        rr.left() + col as f32 * side + 3.,
                                        rr.top(),
                                        side - 5.,
                                        rr.height() - 2.,
                                    );
                                    if !ui.is_rect_visible(cell) {
                                        continue;
                                    }
                                    let b = ui
                                        .interact(
                                            cell,
                                            ui.make_persistent_id(("library", k)),
                                            Sense::click_and_drag(),
                                        )
                                        .on_hover_cursor(CursorIcon::Grab)
                                        .on_hover_text(shape.name);
                                    let active = self.tool == shape.name;
                                    ui.painter().rect(
                                        cell,
                                        9,
                                        if b.hovered() || active {
                                            s.over
                                        } else {
                                            s.sheet
                                        },
                                        Stroke::new(
                                            1.0_f32,
                                            if active { s.accent } else { s.edge },
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    let tex = self.palette.entry(k).or_insert_with(|| {
                                        let pix = self
                                            .renderer
                                            .raster(&drawing::palette_item(k, self.dark), 162, 108)
                                            .unwrap();
                                        ui.ctx().load_texture(
                                            shape.name,
                                            egui::ColorImage::from_rgba_premultiplied(
                                                [162, 108],
                                                pix.data(),
                                            ),
                                            Default::default(),
                                        )
                                    });
                                    picture(
                                        ui,
                                        tex,
                                        Rect::from_center_size(
                                            cell.center() - vec2(0., 8.),
                                            vec2(side * 0.57, side * 0.38),
                                        ),
                                    );
                                    let sz = (side * 1.58 / shape.name.len().max(1) as f32)
                                        .clamp(9., 11.6);
                                    label(
                                        ui,
                                        cell.center_bottom() - vec2(0., 12.),
                                        Align2::CENTER_CENTER,
                                        shape.name,
                                        sz,
                                        s.fg,
                                    );
                                    if b.clicked() {
                                        choose = Some(k)
                                    }
                                    if b.drag_started() {
                                        self.place = Some(k)
                                    }
                                }
                            }
                        }
                    });
            },
        );
        if let Some(k) = choose {
            self.choose(LIBRARY[k].name);
        }
        label(
            ui,
            r.center_bottom() - vec2(0., 22.),
            Align2::CENTER_CENTER,
            "Drag a shape or click to place",
            12.,
            s.muted,
        );
    }
    fn styles(&mut self, ui: &mut Ui, s: Style, r: Rect) {
        card(ui, r, s);
        let chosen = self.selection.map(|k| &self.items()[k]);
        let c = chosen.map(|i| i.color).unwrap_or(self.color);
        let exact = chosen.map(|i| i.exact_color).unwrap_or(self.ink.exact);
        let factor = self.zoom.clamp(0.42, 1.4);
        let w = chosen.map(|i| i.width * factor).unwrap_or(self.width);
        let filled = chosen.map(|i| i.fill != 0).unwrap_or(self.filled);
        let (mut new_width, mut new_fill) = (w, filled);
        for (idx, color) in PALETTE.into_iter().enumerate() {
            let p = r.left_center() + vec2(23. + idx as f32 * 29., 0.);
            let value = rgb(display(color, self.dark && self.file.board()));
            ui.painter().circle_filled(p, 9., value);
            if c == color && !exact {
                ui.painter()
                    .circle_stroke(p, 12., Stroke::new(1.7_f32, value));
            }
            if tap(ui, Rect::from_center_size(p, Vec2::splat(28.)), "Ink color").clicked() {
                self.apply_ink(color, false);
            }
        }
        if ink::spectrum_button(ui, r.left_center() + vec2(202., 0.), exact.then_some(c), s) {
            self.pick_color(c);
        }
        for (idx, width) in [1.5, 2.4, 4.8].into_iter().enumerate() {
            let p = r.left_center() + vec2(244. + idx as f32 * 32., 0.);
            if (width - w).abs() < 0.2 {
                ui.painter()
                    .rect_filled(Rect::from_center_size(p, Vec2::splat(29.)), 7, s.over);
            }
            ui.painter().line_segment(
                [p - vec2(7., 0.), p + vec2(7., 0.)],
                Stroke::new(width, s.fg),
            );
            if tap(
                ui,
                Rect::from_center_size(p, Vec2::splat(28.)),
                "Stroke width",
            )
            .clicked()
            {
                self.width = width;
                new_width = width;
            }
        }
        if icon(
            ui,
            s,
            rect(r.right() - 42., r.top() + 6., 34., 34.),
            ic::PAINT_BUCKET,
            "Toggle shape fill",
            filled,
        ) {
            self.filled = !filled;
            new_fill = !filled;
        }
        if (new_width, new_fill) != (w, filled)
            && let Some(k) = self.selection
        {
            self.checkpoint();

            let item = &mut self.items_mut()[k];
            item.width = new_width / factor;
            if new_fill != filled {
                item.fill = if new_fill { item.tint() } else { 0 };
            }
            self.change();
        }
    }
    fn controls(&mut self, ui: &mut Ui, s: Style, zoom: Rect, nav: Rect) {
        card(ui, zoom, s);
        let x = zoom.left();
        let y = zoom.top() + 6.;
        if icon(
            ui,
            s,
            rect(x + 4., y, 31., 33.),
            ic::MINUS,
            "Zoom out",
            false,
        ) {
            self.zoom = (self.zoom / 1.2).max(0.08);
            self.redraw = true;
        }
        label(
            ui,
            zoom.left_center() + vec2(59., 0.),
            Align2::CENTER_CENTER,
            &format!("{:.0}%", self.zoom * 100.),
            12.5,
            s.fg,
        );
        if icon(
            ui,
            s,
            rect(x + 83., y, 29., 33.),
            ic::PLUS,
            "Zoom in",
            false,
        ) {
            self.zoom = (self.zoom * 1.2).min(8.);
            self.redraw = true;
        }
        if icon(
            ui,
            s,
            rect(x + 113., y, 31., 33.),
            ic::FRAME_CORNERS,
            "Fit content   Ctrl+0",
            false,
        ) {
            self.fit = true;
        }
        if !self.file.board() {
            card(ui, nav, s);
            let n = self.file.project.page;
            if icon(
                ui,
                s,
                rect(nav.left() + 5., y, 32., 33.),
                ic::CARET_LEFT,
                "Previous page",
                false,
            ) && n > 0
            {
                self.page(n - 1)
            }
            label(
                ui,
                nav.center(),
                Align2::CENTER_CENTER,
                &format!("{} / {}", n + 1, self.file.project.pages.len()),
                14.,
                s.fg,
            );
            if tap(ui, nav.shrink2(vec2(40., 4.)), "Go to page").clicked() {
                self.show("Go to page")
            }
            if icon(
                ui,
                s,
                rect(nav.right() - 37., y, 32., 33.),
                ic::CARET_RIGHT,
                "Next page",
                false,
            ) {
                self.page(n + 1)
            }
        } else {
            let right = nav.right();
            if icon(
                ui,
                s,
                rect(right - 36., y, 34., 34.),
                ic::ARROWS_OUT,
                "Focus mode   F11",
                false,
            ) {
                self.full = true;
                self.fit = true;
            }
            if icon(
                ui,
                s,
                rect(right - 76., y, 34., 34.),
                ic::DOTS_NINE,
                "Toggle grid",
                false,
            ) {
                self.grid = !self.grid;
            }
            if icon(
                ui,
                s,
                rect(right - 116., y, 34., 34.),
                ic::NOTE_PENCIL,
                "Board comments",
                false,
            ) {
                self.show("Comments")
            }
            if self.selection.is_some()
                && icon(
                    ui,
                    s,
                    rect(right - 156., y, 34., 34.),
                    ic::TRASH,
                    "Remove object",
                    false,
                )
            {
                self.delete();
            }
        }
    }

    fn canvas(&mut self, ui: &mut Ui, s: Style, c: Rect, bars: &[Rect]) {
        let ctx = ui.ctx().clone();
        let board = self.file.board();
        let area = self.file.area(self.file.project.page);
        let doc_dark = self.dark && board;
        let presenting = self.doc.show.is_some();
        let advance = self.doc.show.as_ref().is_some_and(|show| !show.draw);
        if presenting && (self.fit || self.last_rect != c) {
            self.zoom = (c.width() / area.width()).min(c.height() / area.height());
            self.center = area.center();
            self.fit = false;
            self.redraw = true;
        } else if self.fit || (!board && self.last_rect != c) {
            self.zoom = (((c.width() - 72.) / area.width()).min(
                (c.height()
                    - if self.full {
                        45.
                    } else if !board && c.width() < 788. {
                        266.
                    } else {
                        195.
                    })
                    / area.height(),
            ))
            .clamp(0.08, if board { 1.75 } else { 1.5 });
            if board && self.items().is_empty() {
                self.zoom = 1.;
            }
            self.center = area.center();
            self.fit = false;
            self.redraw = true;
        }
        if self.last_rect != c {
            self.last_rect = c;
            self.redraw = true;
        }
        let screen_center = c.center() + vec2(0., if self.full { 0. } else { 5. });
        let cursor = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
        let allowed = |p: Pos2| c.contains(p) && !bars.iter().any(|b| b.expand(4.).contains(p));
        if self.panel.is_empty() && !advance {
            if let Some(p) = cursor.filter(|p| allowed(*p)) {
                let (wheel, z) = ui.input(|i| (i.raw_scroll_delta, i.zoom_delta()));
                if !presenting && (z != 1. || wheel.y != 0.) {
                    let scale = if z != 1. { z } else { (wheel.y * 0.0024).exp() };
                    let new_zoom = (self.zoom * scale).clamp(0.08, 8.);
                    self.center += (p - screen_center) * (self.zoom.recip() - new_zoom.recip());
                    self.zoom = new_zoom;
                    self.redraw = true;
                }
                let hand = ui.input(|i| i.key_down(Key::Space)) || self.tool == "Pan";
                ctx.set_cursor_icon(if hand {
                    CursorIcon::Grab
                } else if self.tool == "Select" {
                    CursorIcon::Default
                } else {
                    CursorIcon::Crosshair
                });
            }
            let world = |p: Pos2, center: Pos2, z: f32| center + (p - screen_center) / z;
            let mut release = false;
            let space = ui.input(|i| i.key_down(Key::Space));
            let events = ui.input(|i| i.events.clone());
            for evt in events {
                match evt {
                    Event::Touch { force, .. } => self.stroke_force = force.unwrap_or(0.),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed: true,
                        ..
                    } if allowed(pos) && self.place.is_none() => {
                        let p = world(pos, self.center, self.zoom);
                        if button == PointerButton::Secondary {
                            self.selection = self.hit(p);
                            if self.selection.is_some() {
                                self.show("Object");
                            }
                        } else if self.file.board()
                            || area.contains(p)
                            || space
                            || button == PointerButton::Middle
                        {
                            self.last = pos;
                            self.pointer_down(p, space || button == PointerButton::Middle);
                        }
                    }
                    Event::PointerMoved(p) if !matches!(self.drag, Drag::None) => {
                        let delta = (p - self.last) / self.zoom;
                        self.last = p;
                        let mut v = world(p, self.center, self.zoom);
                        if !board {
                            v = area.clamp(v);
                        }
                        self.pointer_move(v, delta, ui.input(|i| i.modifiers.shift));
                    }
                    Event::PointerButton {
                        pos,
                        pressed: false,
                        ..
                    } => {
                        if let Some(k) = self.place.take()
                            && allowed(pos)
                        {
                            self.choose(LIBRARY[k].name);
                            self.pointer_down(world(pos, self.center, self.zoom), false);
                        }
                        release = true;
                        self.end(allowed(pos) && !ui.input(|i| i.modifiers.alt));
                        self.stroke_force = 0.;
                    }
                    _ => {}
                }
            }
            if release
                && ui.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.button_double_clicked(PointerButton::Primary)
                })
                && cursor.is_some_and(allowed)
                && self.selection.is_some()
            {
                self.show("Label");
            }
        }
        let painter = ui.painter().with_clip_rect(c);
        if board && self.grid {
            let mut spacing = 21. * self.zoom;
            while spacing < 15. {
                spacing *= 2.
            }
            while spacing > 34. {
                spacing /= 2.
            }
            let ox = (screen_center.x - self.center.x * self.zoom - c.left()).rem_euclid(spacing);
            let oy = (screen_center.y - self.center.y * self.zoom - c.top()).rem_euclid(spacing);
            let mut x = c.left() + ox;
            while x < c.right() {
                let mut y = c.top() + oy;
                while y < c.bottom() {
                    painter.circle_filled(pos2(x, y), 0.92, s.grid);
                    y += spacing;
                }
                x += spacing;
            }
        }
        let screen = |p: Pos2| screen_center + (p - self.center) * self.zoom;
        let mut clip = c;
        if !board {
            let r = Rect::from_min_max(screen(area.min), screen(area.max));
            clip = r.intersect(c);
            painter.rect_filled(
                r.expand(5.).translate(vec2(0., 3.)),
                6,
                Color32::from_black_alpha(14),
            );
            painter.rect_filled(r, 0, Color32::WHITE);
            if self.page_tex.is_none() {
                let result = self
                    .file
                    .page_png(self.file.project.page, &self.renderer)
                    .and_then(|b| texture(&ctx, "document", &b));
                match result {
                    Ok(img) => self.page_tex = Some(img),
                    Err(e) => {
                        self.status =
                            Some((format!("Could not render page. {e:#}"), Instant::now()));
                        self.page_tex = Some(ctx.load_texture(
                            "error",
                            egui::ColorImage::filled([1, 1], Color32::WHITE),
                            Default::default(),
                        ));
                    }
                }
            }
            if let Some(tex) = &self.page_tex {
                painter.image(
                    tex.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        if self.redraw {
            self.redraw = false;
            if self.items().is_empty() {
                self.overlay = None;
            } else {
                let rect = Rect::from_min_max(
                    self.center + (c.min - screen_center) / self.zoom,
                    self.center + (c.max - screen_center) / self.zoom,
                );
                let svg = drawing::svg(self.items(), rect, doc_dark, false);
                let k = ctx
                    .pixels_per_point()
                    .min(3800. / c.width().max(c.height()));
                if let Ok(pix) = self.renderer.raster(
                    &svg,
                    (k * c.width()).round() as u32,
                    (k * c.height()).round() as u32,
                ) {
                    let image = egui::ColorImage::from_rgba_premultiplied(
                        [pix.width() as _, pix.height() as _],
                        pix.data(),
                    );
                    if let Some(tex) = &mut self.overlay {
                        tex.set(image, Default::default())
                    } else {
                        self.overlay = Some(ctx.load_texture("ink", image, Default::default()));
                    }
                }
            }
        }
        if let Some(img) = &self.overlay {
            painter.with_clip_rect(clip).image(
                img.id(),
                c,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        if let Some(i) = self.selection.and_then(|idx| self.items().get(idx)) {
            let r = if i.line() {
                let (a, b) = i.endpoints(self.items());
                Rect::from_two_pos(screen(a), screen(b))
            } else {
                Rect::from_two_pos(screen(i.a), screen(i.b))
            };
            painter.rect_stroke(
                r.expand(5.),
                5,
                Stroke::new(1.4_f32, s.accent),
                StrokeKind::Outside,
            );
            if !i.free() {
                let p = if i.line() {
                    screen(i.endpoints(self.items()).1)
                } else {
                    r.max
                };
                painter.circle(p, 5., s.sheet, Stroke::new(2.0_f32, s.accent));
            }
        }
        if self.panel.is_empty()
            && !advance
            && self.place.is_none()
            && matches!(self.tool.as_str(), "Pencil" | "Highlight")
            && !ui.input(|i| i.key_down(Key::Space))
            && !matches!(self.drag, Drag::Pan)
            && let Some(p) = ui
                .input(|i| i.pointer.hover_pos())
                .filter(|p| allowed(*p) && clip.contains(*p))
        {
            ctx.set_cursor_icon(CursorIcon::None);
            let color = if self.tool == "Highlight" && self.color == INK && !self.ink.exact {
                0xffd52d
            } else {
                display(self.color, doc_dark && !self.ink.exact)
            };
            ink::pen(ui.painter(), p, rgb(color), self.tool == "Highlight");
        }
        // Preview exactly which connector the drop will affect. Alt bypasses snapping.
        if let Some(p) = cursor.filter(|p| allowed(*p))
            && !ui.input(|i| i.modifiers.alt)
            && self.panel.is_empty()
        {
            let hit = if self.place.is_some_and(|i| LIBRARY[i].name != "Frame") {
                let pos = self.center + (p - screen_center) / self.zoom;
                connect::target(
                    self.items(),
                    0,
                    Rect::from_center_size(pos, vec2(146., 96.) / self.zoom),
                    self.zoom,
                )
            } else {
                self.drop_target().map(|(_, target)| target)
            };
            if let Some(target) = hit {
                let arrow = &self.items()[target.line];
                let (a, b) = arrow.endpoints(self.items());
                let (a, b) = (screen(a), screen(b));
                let glow = Stroke::new(5_f32, s.accent.gamma_multiply(0.6));
                let paint = painter.with_clip_rect(clip);
                if arrow.kind == "Elbow" {
                    let bend = pos2(b.x, a.y);
                    paint.line_segment([a, bend], glow);
                    paint.line_segment([bend, b], glow);
                } else {
                    paint.line_segment([a, b], glow);
                }
                paint.circle(
                    screen(target.point),
                    6.,
                    s.sheet,
                    Stroke::new(2_f32, s.accent),
                );
                let tip = if target.join == connect::Join::Split {
                    "Insert on connector"
                } else {
                    "Connect endpoint"
                };
                let badge =
                    Rect::from_center_size(screen(target.point) - vec2(0., 65.), vec2(144., 26.));
                paint.rect_filled(badge, 7., s.solid);
                paint.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    tip,
                    FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
        }
        if let (Some(idx), Some(p)) = (self.place, cursor) {
            if let Some(tex) = self.palette.get(&idx) {
                let preview = Rect::from_center_size(p, vec2(94., 63.));
                ui.painter().rect(
                    preview.expand(3.),
                    10.,
                    s.sheet,
                    Stroke::new(1.5_f32, s.accent),
                    StrokeKind::Outside,
                );
                picture(ui, tex, preview);
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }
    fn window(&mut self, ctx: &Context) {
        if self.panel.is_empty() {
            return;
        }
        let panel = self.panel.clone();
        let mut done = false;
        let size = match panel.as_str() {
            "PDF tools" => 740.,
            "Edit text" => 578.,
            _ => 396.,
        };
        egui::Window::new(&panel)
            .id(egui::Id::new(("dialog", &panel)))
            .default_width(size)
            .title_bar(false)
            .frame(egui::Frame::window(&ctx.style()).inner_margin(18))
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                done = self.panel_contents(ui, &panel, size);
            });
        if done {
            self.panel.clear();
        }
    }
    fn panel_contents(&mut self, ui: &mut Ui, panel: &str, size: f32) -> bool {
        let ctx = ui.ctx().clone();
        let mut done = false;
        ui.set_min_width(size.min(ctx.screen_rect().width() - 80.));
        ui.spacing_mut().item_spacing = vec2(9., 9.);
        let s = style(self.dark);
        let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
        ui.painter().text(
            top.left_center(),
            Align2::LEFT_CENTER,
            panel,
            FontId::new(19., egui::FontFamily::Name("strong".into())),
            s.fg,
        );
        let close = Rect::from_center_size(top.right_center() - vec2(15., 0.), Vec2::splat(30.));
        if icon(ui, s, close, ic::X, "Close   Esc", false) {
            return true;
        }
        ui.add_space(5.);
        match panel {
            "Updates" => done = self.update_panel(ui),
            "Settings" => {
                ui.label("Appearance");
                ui.horizontal(|u| {
                    for (t, n) in [
                        (ThemePreference::System, "System"),
                        (ThemePreference::Light, "Light"),
                        (ThemePreference::Dark, "Dark"),
                    ] {
                        if u.selectable_value(&mut self.theme, t, n).clicked() {
                            ctx.set_theme(t);
                            let _ = atomic(&self.root.join("theme"), n.to_lowercase().as_bytes());
                        }
                    }
                });
                ui.checkbox(&mut self.grid, "Dotted board background");
                ui.separator();
                if ui.button("Check for updates…").clicked() {
                    self.show("Updates");
                }
                ui.label("Keyboard shortcuts");
                egui::ScrollArea::vertical()
                    .max_height((ui.ctx().screen_rect().height() - 365.).clamp(120., 420.))
                    .show(ui, |ui| {
                        for (k, v) in [
                            ("Ctrl + O", "Open PDF, PowerPoint or board"),
                            ("Ctrl + N", "New board"),
                            ("Ctrl + W", "Return to Home"),
                            ("Ctrl + K", "Find a project"),
                            ("Ctrl + S", "Save draft"),
                            ("Ctrl + Shift + S", "Export a copy"),
                            ("P / M / E", "Pencil, marker and eraser"),
                            ("Space + drag", "Pan"),
                            ("Double-click", "Edit a label"),
                            ("Right-click", "Object options"),
                            ("Alt + drop", "Place without connecting"),
                            ("Ctrl + E", "Edit existing text"),
                            ("F5 / Shift + F5", "Present from start / here"),
                            ("F11 / Esc", "Full screen / return"),
                        ] {
                            ui.horizontal(|u| {
                                u.add_sized(
                                    vec2(150., 20.),
                                    egui::Label::new(
                                        egui::RichText::new(shortcut(k).as_ref()).strong(),
                                    ),
                                );
                                u.label(v);
                            });
                        }
                    });
                ui.separator();
                ui.label(format!(
                    "JustRite {}  ·  Native Rust",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            "Move to Trash" | "Delete permanently" => {
                done = self.trash_confirmation(ui);
            }
            "Earlier projects" => {
                ui.label("Open a copy in your project library. Older files stay in their original workspace.");
                egui::ScrollArea::vertical().max_height(300.).show(ui, |u| {
                    for (name, path) in files::earlier_projects(&self.root) {
                        if u.button(clip_name(&name, 52)).clicked() {
                            self.load(Some(path));
                            if !self.home.visible {
                                self.file.project.title = name;
                                self.change();
                            }
                        }
                    }
                });
            }
            "Edit text" => {
                done = self.text_panel(ui);
            }
            "Custom color" => {
                done = self.color_panel(ui);
            }
            "Object" => {
                if ui.button("Edit label").clicked() {
                    self.show("Label")
                }
                if let Some(i) = self.selection {
                    if self.items()[i].line() {
                        let mut style = self.items()[i].kind.clone();
                        egui::ComboBox::from_label("Connector")
                            .selected_text(&style)
                            .show_ui(ui, |u| {
                                for v in drawing::CONNECTORS {
                                    u.selectable_value(&mut style, (*v).into(), *v);
                                }
                            });
                        if self.items()[i].kind != style {
                            self.checkpoint();
                            self.items_mut()[i].kind = style;
                            self.change();
                        }
                    }
                    if ui.button("Duplicate").clicked() {
                        self.duplicate(self.items()[i].clone());
                        done = true;
                    }
                    if ui.button("Bring to front").clicked() {
                        self.checkpoint();
                        let item = self.items_mut().remove(i);
                        self.items_mut().push(item);
                        self.selection = Some(self.items().len() - 1);
                        self.change();
                        done = true;
                    }
                    if ui.button("Send to back").clicked() {
                        self.checkpoint();
                        let item = self.items_mut().remove(i);
                        self.items_mut().insert(0, item);
                        self.selection = Some(0);
                        self.change();
                        done = true;
                    }
                    if ui.button("Delete").clicked() {
                        self.delete();
                        done = true;
                    }
                }
            }
            "Save as" => {
                if self
                    .file
                    .project
                    .pages
                    .iter()
                    .flatten()
                    .any(|i| i.kind == "Redact")
                {
                    ui.label("Only the exported PDF flattens redactions. Editable copies retain the entire original.");
                } else {
                    ui.label("Choose a format and save a separate copy.");
                }
                let formats = match self.file.project.kind.as_str() {
                    "pptx" => vec![("pptx", "Edited PowerPoint"), ("pdf", "PDF of slides")],
                    "pdf" => vec![("pdf", "Edited PDF")],
                    _ => vec![
                        ("png", "PNG image"),
                        ("svg", "SVG drawing"),
                        ("pdf", "PDF document"),
                    ],
                };
                for (ext, name) in formats
                    .into_iter()
                    .chain([("justrite", "Editable JustRite copy")])
                {
                    if ui
                        .add_sized(
                            vec2(384., 36.),
                            egui::Button::new(format!("{}    ·    {name}", ext.to_uppercase())),
                        )
                        .clicked()
                    {
                        self.export(ext);
                    }
                }
                if self.file.project.kind == "pptx" {
                    ui.label("Text and slide order stay editable in PowerPoint. Ink is added as a transparent picture. Review complex layouts in PowerPoint.");
                }
            }
            "Comments" => {
                egui::ScrollArea::vertical().max_height(205.).show(ui, |u| {
                    for c in &self.file.project.comments {
                        u.label(c);
                        u.separator();
                    }
                });
                ui.text_edit_multiline(&mut self.buffer);
                if ui.button("Add comment").clicked() && !self.buffer.trim().is_empty() {
                    self.file
                        .project
                        .comments
                        .push(std::mem::take(&mut self.buffer));
                    self.change();
                }
            }
            "PDF tools" => {
                let src = self.file.source();
                if let Some(t) = self.toolbox.ui(
                    ui,
                    (self.file.project.kind == "pdf").then_some(src.as_path()),
                ) {
                    if self.file.project.kind != "pdf" {
                        self.open();
                    }
                    if self.file.project.kind != "pdf" {
                        self.notify("Open a PDF to use this tool");
                    } else if t == "Edit text" {
                        self.edit_text();
                    } else if t == "Organize" || t == "Redact" {
                        self.show(&t)
                    } else {
                        self.choose(&t);
                        done = true;
                    }
                }
            }
            "Organize" => {
                ui.label("Enter pages in the order you want, including repeats and ranges such as 3,1-2. This creates a new PDF from the original.");
                ui.text_edit_singleline(&mut self.buffer);
                if ui.button("Save reordered PDF…").clicked()
                    && self.file.project.kind == "pdf"
                    && let Some(dest) = rfd::FileDialog::new()
                        .set_file_name("Reordered.pdf")
                        .save_file()
                {
                    let work = || -> Result<()> {
                        let mut job = crate::tools::Job::new()?;
                        job.add("original.pdf", &fs::read(self.file.source())?)?;
                        job.steps = serde_json::from_value(
                            serde_json::json!([{"op":"reorder","options":{"pages":self.buffer}}]),
                        )?;
                        atomic(&dest, &job.run()?.bytes)
                    };
                    if let Err(e) = work() {
                        self.notify(e.to_string())
                    } else {
                        done = true;
                    }
                }
            }
            "Redact" => {
                ui.label("Drag a box over each area. Use Save as and choose PDF to flatten all pages and remove hidden text. Editable drafts still include the original.");
                if ui.button("Draw redactions").clicked() {
                    self.choose("Redact");
                    done = true;
                }
            }
            _ => {
                let field = if panel == "Label" {
                    egui::TextEdit::multiline(&mut self.buffer).desired_rows(3)
                } else {
                    egui::TextEdit::singleline(&mut self.buffer)
                };
                let resp = ui.add(field.desired_width(390.));
                if self.focus {
                    resp.request_focus();
                    self.focus = false;
                }
                if ui.button("Apply").clicked()
                    || ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift)
                {
                    let text = self.buffer.trim().to_owned();
                    match panel {
                        "Label" => {
                            if let Some(k) = self.selection {
                                self.checkpoint();
                                self.items_mut()[k].label = text;
                                self.change();
                            }
                        }
                        "Rename" if !text.is_empty() => {
                            self.file.project.title = text;
                            self.change();
                        }
                        "Go to page" => {
                            if let Ok(n) = text.parse::<usize>() {
                                self.page(n.saturating_sub(1));
                            }
                        }
                        _ => {}
                    }
                    done = true;
                }
            }
        }
        ui.add_space(4.);

        done
    }
}
