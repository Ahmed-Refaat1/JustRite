//! Document navigation, source text editing and full-screen presentation.
use super::*;
use crate::studio::{
    content::{Changes, Run},
    slides::Deck,
};
use std::sync::mpsc;

#[derive(Default)]
pub(in crate::studio) struct DocumentView {
    pub(super) shapes: bool,
    pub(in crate::studio) follow: bool,
    pub(in crate::studio) show: Option<Show>,
    previews: HashMap<usize, Option<TextureHandle>>,
    receiving: Option<mpsc::Receiver<(usize, Option<egui::ColorImage>)>>,
    runs: Vec<Run>,
    changes: Changes,
    filter: String,
    message: String,
}
pub(in crate::studio) struct Show {
    previous: String,
    pub(in crate::studio) draw: bool,
    moved: Instant,
    wheel: Option<Instant>,
    cursor: Option<Pos2>,
}
impl DocumentView {
    pub(in crate::studio) fn new() -> Self {
        Self {
            follow: true,
            ..Self::default()
        }
    }
    pub(in crate::studio) fn clear_previews(&mut self) {
        self.previews.clear();
        self.receiving = None;
    }
}

impl Studio {
    // At most one in-flight decode, only for a visible page. The worker has
    // no access to live editing state and never writes inside the project.
    fn thumbnail(&mut self, ui: &Ui, index: usize) -> Option<&TextureHandle> {
        if !self.doc.previews.contains_key(&index) && self.doc.receiving.is_none() {
            let p = &self.file.project;
            let cache = self.file.dir.join(p.preview_name(index));
            let source = self.file.source();
            let is_deck = p.kind == "pptx";
            let src = p.source_index(index);
            let changes = p.edits.get(&src).cloned();
            let ctx = ui.ctx().clone();
            let (tx, rx) = mpsc::channel();
            self.doc.receiving = Some(rx);
            std::thread::spawn(move || {
                let render = || -> Result<egui::ColorImage> {
                    let image = if cache.is_file() {
                        image::open(&cache)?.thumbnail(288, 288)
                    } else {
                        let data = if is_deck {
                            Deck::open(&source)?.render(
                                src,
                                &Renderer::new(),
                                changes.as_ref(),
                                288,
                            )?
                        } else {
                            files::render_pdf(&source, src, changes.as_ref(), 288)?
                        };
                        image::load_from_memory(&data)?
                    }
                    .into_rgba8();
                    Ok(egui::ColorImage::from_rgba_unmultiplied(
                        [image.width() as _, image.height() as _],
                        image.as_raw(),
                    ))
                };
                let _ = tx.send((index, render().ok()));
                ctx.request_repaint();
            });
        }
        self.doc.previews.get(&index)?.as_ref()
    }
    pub(super) fn document_sidebar(&mut self, ui: &mut Ui, s: Style, r: Rect) {
        let p = self.file.project.page;
        let count = self.file.project.pages.len();
        let deck = self.file.project.kind == "pptx";
        let w = r.width();
        let y = r.top();
        ui.painter().rect_filled(r, 0, s.sheet);
        ui.painter()
            .vline(r.right(), r.y_range(), Stroke::new(1_f32, s.edge));
        let group = rect(12., y + 12., w - 24., 35.);
        ui.painter().rect_filled(group, 9, s.canvas);
        for (idx, name) in [if deck { "Slides" } else { "Pages" }, "Shapes"]
            .into_iter()
            .enumerate()
        {
            let slot = rect(
                group.left() + idx as f32 * group.width() * 0.5,
                group.top(),
                group.width() * 0.5,
                35.,
            )
            .shrink(2.);
            let active = (idx == 1) == self.doc.shapes;
            let hit = tap(ui, slot, name);
            if active || hit.hovered() {
                ui.painter().rect_filled(slot, 7, s.over);
            }
            label(
                ui,
                slot.center(),
                Align2::CENTER_CENTER,
                name,
                13.,
                if active { s.accent } else { s.muted },
            );
            if hit.clicked() {
                self.doc.shapes = idx == 1;
                self.doc.follow = true;
                self.fit = true;
            }
        }
        if self.doc.shapes {
            self.library(
                ui,
                s,
                Rect::from_min_max(r.left_top() + vec2(0., 53.), r.max),
            );
            return;
        }
        if let Some(rx) = &self.doc.receiving {
            match rx.try_recv() {
                Ok((page, thumb)) => {
                    self.doc.receiving = None;
                    self.doc.previews.insert(
                        page,
                        thumb.map(|im| {
                            ui.ctx()
                                .load_texture("mini", im, egui::TextureOptions::LINEAR)
                        }),
                    );
                }
                Err(mpsc::TryRecvError::Disconnected) => self.doc.receiving = None,
                _ => {}
            }
        }
        let body = rect(0., y + 59., w - 2., r.height() - 119.);
        let mut visible = vec![];
        let mut clicked = None;
        let go = self.doc.follow;
        self.doc.follow = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |u| {
            u.set_clip_rect(body);
            egui::ScrollArea::vertical()
                .id_salt(("strip", &self.file.dir))
                .auto_shrink([false, false])
                .show(u, |u| {
                    u.spacing_mut().item_spacing = Vec2::ZERO;
                    for i in 0..count {
                        let [dx, dy] = self.file.project.sizes[i];
                        let k = ((w - 55.) / dx).min(178. / dy);
                        let (row, resp) =
                            u.allocate_exact_size(vec2(w - 10., k * dy + 22.), Sense::click());
                        if i == p && go {
                            resp.scroll_to_me(None);
                        }
                        if !u.is_rect_visible(row) {
                            continue;
                        }
                        visible.push(i);
                        let thumb = rect(34., row.top() + 9., dx * k, dy * k);
                        let selected = i == p;
                        if selected || resp.hovered() {
                            u.painter()
                                .rect_filled(row.shrink2(vec2(6., 1.)), 9, s.over);
                        }
                        label(
                            u,
                            pos2(28., thumb.top() + 1.),
                            Align2::RIGHT_TOP,
                            &(i + 1).to_string(),
                            11.,
                            if selected { s.accent } else { s.muted },
                        );
                        u.painter().rect_filled(thumb, 2, Color32::WHITE);
                        if let Some(tex) = self.thumbnail(u, i) {
                            picture(u, tex, thumb);
                        } else {
                            label(
                                u,
                                thumb.center(),
                                Align2::CENTER_CENTER,
                                "…",
                                18.,
                                rgb(0x8a96ab),
                            );
                        }
                        u.painter().rect_stroke(
                            thumb.expand(2.),
                            4,
                            Stroke::new(
                                if selected { 2_f32 } else { 1_f32 },
                                if selected { s.solid } else { s.edge },
                            ),
                            StrokeKind::Inside,
                        );
                        if !self.file.project.pages[i].is_empty() {
                            let point = thumb.right_bottom() - vec2(8., 6.);
                            u.painter().circle_filled(point, 10., s.solid);
                            label(
                                u,
                                point,
                                Align2::CENTER_CENTER,
                                ic::PENCIL_SIMPLE,
                                13.,
                                Color32::WHITE,
                            );
                        }
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            clicked = Some(i)
                        }
                    }
                });
        });
        self.doc.previews.retain(|idx, _| visible.contains(idx));
        if let Some(i) = clicked {
            self.page(i);
        }
        let cy = r.bottom() - 49.;
        ui.painter()
            .hline(0.0..=w, cy - 10., Stroke::new(1_f32, s.edge));
        label(
            ui,
            pos2(15., cy + 18.),
            Align2::LEFT_CENTER,
            &format!("{} / {count}", p + 1),
            13.,
            s.muted,
        );
        for (idx, glyph, hint) in [
            (0, ic::ARROW_UP, "Move earlier"),
            (1, ic::ARROW_DOWN, "Move later"),
        ] {
            let b = rect(w - 87. + idx as f32 * 37., cy, 34., 35.);
            let dest = if idx == 0 {
                p.checked_sub(1)
            } else {
                (p + 1 < count).then_some(p + 1)
            };
            if let Some(to) = dest {
                if icon(ui, s, b, glyph, hint, false) {
                    self.file.project.move_page(to);
                    self.doc.clear_previews();
                    self.doc.follow = true;
                    self.change();
                }
            } else {
                label(ui, b.center(), Align2::CENTER_CENTER, glyph, 19., s.edge);
            }
        }
    }
    pub(in crate::studio) fn edit_text(&mut self) {
        self.doc.filter.clear();
        self.doc.message.clear();
        let p = &self.file.project;
        self.doc.changes = p
            .edits
            .get(&p.source_index(p.page))
            .cloned()
            .unwrap_or_default();
        self.doc.runs = match self.file.text_runs() {
            Ok(list) => list,
            Err(e) => {
                self.doc.message = format!("{e:#}");
                vec![]
            }
        };
        self.show("Edit text");
    }
    pub(super) fn text_panel(&mut self, ui: &mut Ui) -> bool {
        let slide = self.file.project.kind == "pptx";
        let n = self.file.project.page + 1;
        let runs = self.doc.runs.len();
        ui.label(format!(
            "{} {n}    ·    {runs} editable text sections",
            if slide { "Slide" } else { "Page" }
        ));
        if runs == 0 {
            ui.label(if slide{"No editable text on this slide. Use the Text tool to add a label."}else{"No supported text on this page. For a scan, try OCR in PDF tools or add a label with the Text tool."});
        } else {
            ui.label("Click a line to edit the document text. Keep replacements close to the original length to avoid overlap.");
            ui.add(
                egui::TextEdit::singleline(&mut self.doc.filter)
                    .hint_text("Find text on this page")
                    .desired_width(f32::INFINITY),
            );
            let query = self.doc.filter.trim().to_lowercase();
            let mut matches = 0;
            egui::ScrollArea::vertical()
                .id_salt(("runs", n))
                .max_height((ui.ctx().screen_rect().height() - 336.).clamp(132., 342.))
                .show(ui, |u| {
                    for run in &self.doc.runs {
                        let key = run.key;
                        let mut v = self.doc.changes.get(&key).unwrap_or(&run.original).clone();
                        if !query.is_empty()
                            && !run.original.to_lowercase().contains(&query)
                            && !v.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        matches += 1;
                        u.push_id(key, |u| {
                            u.horizontal(|u| {
                                let len = u.available_width() - 86.;
                                if u.add_sized(
                                    [len, 32.],
                                    egui::TextEdit::singleline(&mut v)
                                        .char_limit(4096)
                                        .hint_text("Empty text"),
                                )
                                .on_hover_text(&run.original)
                                .changed()
                                {
                                    if v == run.original {
                                        self.doc.changes.remove(&key);
                                    } else {
                                        self.doc.changes.insert(key, v);
                                    }
                                }
                                if u.add_enabled(
                                    self.doc.changes.contains_key(&key),
                                    egui::Button::new("Reset"),
                                )
                                .on_hover_text("Restore the original text")
                                .clicked()
                                {
                                    self.doc.changes.remove(&key);
                                }
                            });
                        });
                    }
                    if matches == 0 {
                        u.label("No matches");
                    }
                });
        }
        if !self.doc.message.is_empty() {
            ui.colored_label(rgb(0xe05b63), &self.doc.message);
        }
        let mut done = false;
        ui.separator();
        ui.horizontal(|u| {
            if u.add_sized([110., 36.], egui::Button::new("Cancel"))
                .clicked()
            {
                done = true;
            }
            let apply =
                egui::Button::new(egui::RichText::new("Apply changes").color(Color32::WHITE))
                    .fill(style(self.dark).solid)
                    .min_size(vec2(174., 36.));
            if u.add_enabled(runs > 0, apply).clicked() {
                let before = self.snapshot();
                match self
                    .file
                    .apply_text(self.doc.changes.clone(), &self.renderer)
                {
                    Ok(()) => {
                        if before.changes
                            != self
                                .file
                                .project
                                .edits
                                .get(&self.file.project.source_index(n - 1))
                                .cloned()
                        {
                            self.record(before);
                            self.page_tex = None;
                            self.doc.clear_previews();
                            self.change();
                        }
                        done = true;
                    }
                    Err(e) => self.doc.message = format!("{e:#}"),
                }
            }
        });
        if done {
            self.doc.runs = vec![];
            self.doc.changes.clear();
        }
        done
    }
}

impl Studio {
    pub(in crate::studio) fn present(&mut self, ctx: &Context, from_start: bool) {
        if self.file.board() || self.doc.show.is_some() {
            return;
        }
        if from_start && self.file.project.page != 0 {
            self.page(0);
        }
        self.clear_selection();
        self.place = None;
        self.status = None;
        self.doc.clear_previews();
        self.doc.show = Some(Show {
            previous: self.tool.clone(),
            draw: false,
            moved: Instant::now(),
            wheel: None,
            cursor: None,
        });
        self.full = true;
        self.fit = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        ctx.request_repaint();
    }
    pub(in crate::studio) fn stop_show(&mut self, ctx: &Context) {
        if let Some(show) = self.doc.show.take() {
            self.choose(&show.previous);
            self.full = false;
            self.fit = true;
            self.doc.follow = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.request_repaint();
        }
    }
    fn navigate(&mut self, ctx: &Context, next: bool) {
        let i = self.file.project.page;
        if next && i + 1 == self.file.project.pages.len() {
            self.stop_show(ctx);
        } else if next {
            self.page(i + 1)
        } else if i > 0 {
            self.page(i - 1)
        }
    }
    fn present_tool(&mut self, tool: &str) {
        self.choose(tool);
        if let Some(state) = &mut self.doc.show {
            state.draw = tool != "Select";
            state.moved = Instant::now();
        }
    }
    pub(in crate::studio) fn show_keys(&mut self, ctx: &Context) {
        let key = |key| ctx.input(|i| i.key_pressed(key));
        if key(Key::F5) || key(Key::F11) {
            self.stop_show(ctx);
        } else if key(Key::Home) {
            self.page(0);
        } else if key(Key::End) {
            self.page(self.file.project.pages.len() - 1);
        } else if key(Key::Space)
            || key(Key::Enter)
            || key(Key::ArrowRight)
            || key(Key::ArrowDown)
            || key(Key::PageDown)
        {
            self.navigate(ctx, true);
        } else if key(Key::Backspace)
            || key(Key::ArrowLeft)
            || key(Key::ArrowUp)
            || key(Key::PageUp)
        {
            self.navigate(ctx, false);
        } else if key(Key::P) {
            self.present_tool("Pencil");
        } else if key(Key::E) {
            self.present_tool("Erase");
        } else if key(Key::M) {
            self.present_tool("Highlight");
        } else if key(Key::V) {
            self.present_tool("Select");
        } else if key(Key::Z) && ctx.input(|i| i.modifiers.command) {
            self.undo(false);
        }
    }
    pub(super) fn slideshow(&mut self, ui: &mut Ui, c: Rect) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(c, 0, Color32::BLACK);
        let bar = Rect::from_center_size(pos2(c.center().x, c.bottom() - 42.), vec2(478., 48.));
        let (pointer, wheel, click, back) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.raw_scroll_delta.y,
                i.pointer.primary_clicked(),
                i.pointer.secondary_clicked(),
            )
        });
        let Some(show) = self.doc.show.as_mut() else {
            return;
        };
        if show.cursor != pointer || pointer.is_some_and(|p| bar.expand(28.).contains(p)) {
            show.moved = Instant::now();
            show.cursor = pointer;
        }
        let draw = show.draw;
        let visible = show.moved.elapsed() < Duration::from_millis(2200);
        let over = pointer.is_some_and(|p| bar.expand(4.).contains(p));
        let scroll = wheel.abs() > 1.
            && show
                .wheel
                .is_none_or(|t| t.elapsed() > Duration::from_millis(280));
        if scroll {
            show.wheel = Some(Instant::now());
        }
        if !over && !draw && (click || back || scroll) {
            self.navigate(&ctx, click || wheel < 0.);
            if !self.full {
                return;
            }
        }
        self.canvas(ui, style(true), c, &[bar]);
        if !visible {
            if !draw {
                ctx.set_cursor_icon(CursorIcon::None);
            }
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(240));
        let s = style(true);
        card(ui, bar, s);
        let b = |x| rect(bar.left() + x, bar.top() + 6., 36., 36.);
        let n = self.file.project.page;
        if icon(ui, s, b(6.), ic::CARET_LEFT, "Previous", false) {
            self.navigate(&ctx, false);
        }
        label(
            ui,
            bar.left_center() + vec2(89., 0.),
            Align2::CENTER_CENTER,
            &format!("{} / {}", n + 1, self.file.project.pages.len()),
            13.5,
            s.fg,
        );
        if icon(ui, s, b(135.), ic::CARET_RIGHT, "Next", false) {
            self.navigate(&ctx, true);
        }
        for (x, glyph, tool, help) in [
            (182., ic::CURSOR, "Select", "Click to advance   V"),
            (222., ic::PENCIL_SIMPLE, "Pencil", "Pencil   P"),
            (262., ic::HIGHLIGHTER, "Highlight", "Highlighter   M"),
            (302., ic::ERASER, "Erase", "Erase ink   E"),
        ] {
            if icon(
                ui,
                s,
                b(x),
                glyph,
                help,
                if draw {
                    self.tool == tool
                } else {
                    tool == "Select"
                },
            ) {
                self.present_tool(tool);
            }
        }
        if ink::spectrum_button(ui, b(342.).center(), Some(self.color), s) {
            self.present_tool("Pencil");
            self.pick_color(self.color);
        }
        if button(
            ui,
            s,
            rect(bar.right() - 88., bar.top() + 6., 81., 36.),
            ic::ARROWS_IN,
            "Exit",
            false,
        ) {
            self.stop_show(&ctx);
        }
    }
}
