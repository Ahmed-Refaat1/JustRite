mod connect;
mod content;
mod drawing;
mod files;
mod library;
mod shapes;
mod slides;
mod toolbox;
mod updates;
mod view;
use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use drawing::{BLUE, INK, Item, Renderer};
use egui::{
    self, Color32, Context, Key, Pos2, Rect, TextureHandle, ThemePreference, Vec2, pos2, vec2,
};
use files::{File, atomic, ext};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub use updates::check_report;

#[derive(Default)]
enum Drag {
    #[default]
    None,
    Pan,
    Move(usize, Pos2),
    Resize(usize),
    Draw(usize),
    Erase,
}
struct Snapshot {
    items: Vec<Item>,
    changes: Option<content::Changes>,
}
impl Snapshot {
    fn cost(&self) -> usize {
        self.items
            .iter()
            .map(|i| {
                std::mem::size_of::<Item>()
                    + i.points.len() * 8
                    + i.pressure.len() * 4
                    + i.label.len()
                    + i.kind.len()
            })
            .sum::<usize>()
            + self
                .changes
                .iter()
                .flat_map(|m| m.values())
                .map(String::len)
                .sum::<usize>()
    }
}
pub struct Studio {
    root: PathBuf,
    home: view::Home,
    doc: view::DocumentView,
    updater: updates::Updater,
    ink: view::Ink,
    file: File,
    renderer: Renderer,
    tool: String,
    selection: Option<usize>,
    drag: Drag,
    last: Pos2,
    center: Pos2,
    zoom: f32,
    fit: bool,
    color: u32,
    filled: bool,
    width: f32,
    grid: bool,
    theme: ThemePreference,
    sidebar: bool,
    palette: HashMap<usize, TextureHandle>,
    dark: bool,
    query: String,
    category: Option<usize>,
    page_tex: Option<TextureHandle>,
    overlay: Option<TextureHandle>,
    redraw: bool,
    last_rect: Rect,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    dirty: Option<Instant>,
    status: Option<(String, Instant)>,
    panel: String,
    buffer: String,
    focus: bool,
    toolbox: toolbox::Toolbox,
    logo: TextureHandle,
    full: bool,
    stroke_force: f32,
    clipboard: Option<Item>,
    place: Option<usize>,
}
fn open_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter(
            "PDF, PowerPoint, boards",
            &["pdf", "pptx", "justrite", "excalidraw"],
        )
        .pick_file()
}
fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> Result<TextureHandle> {
    let im = image::load_from_memory(bytes)?.into_rgba8();
    Ok(ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied([im.width() as _, im.height() as _], im.as_raw()),
        egui::TextureOptions::LINEAR,
    ))
}
pub fn data_dir() -> PathBuf {
    use std::env;
    if let Some(path) = env::var_os("JUSTRITE_DATA").filter(|s| !s.is_empty()) {
        let path = PathBuf::from(path);
        return std::path::absolute(&path).unwrap_or(path);
    }
    let home = || env::home_dir().unwrap_or_default();
    #[cfg(target_os = "macos")]
    let base = home().join("Library/Application Support");
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("AppData/Local"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"));
    base.join("JustRite/Studio")
}
impl Studio {
    pub fn new(ctx: &Context, path: Option<PathBuf>) -> Result<Self> {
        Self::with_root(ctx, path, data_dir())
    }
    fn with_root(ctx: &Context, path: Option<PathBuf>, root: PathBuf) -> Result<Self> {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "Inter".into(),
            egui::FontData::from_static(include_bytes!("../../desktop/fonts/Inter.ttf")).into(),
        );
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "Inter".into());
        fonts.font_data.insert(
            "Inter SemiBold".into(),
            egui::FontData::from_static(include_bytes!("../../desktop/fonts/Inter-SemiBold.ttf"))
                .into(),
        );
        let mut strong = fonts.families[&egui::FontFamily::Proportional].clone();
        strong.insert(0, "Inter SemiBold".into());
        fonts
            .families
            .insert(egui::FontFamily::Name("strong".into()), strong);
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        ctx.set_fonts(fonts);
        view::set_styles(ctx);
        fs::create_dir_all(&root)?;
        let theme = match fs::read_to_string(root.join("theme")).as_deref() {
            Ok("dark") => ThemePreference::Dark,
            Ok("light") => ThemePreference::Light,
            _ => ThemePreference::System,
        };
        ctx.set_theme(theme);
        let mut home = view::Home::new(&root, ctx);
        let ink = view::Ink::new(&root);
        let mut status = None;
        let file = match path {
            Some(path) => match File::open(&root, &path) {
                Ok(file) => {
                    home.visible = false;
                    file
                }
                Err(e) => {
                    status = Some((format!("{e:#}"), Instant::now()));
                    File::blank(&root, false)
                }
            },
            None => File::blank(&root, false),
        };
        let tool = if file.board() { "Select" } else { "Pencil" }.into();
        let color = if file.board() { INK } else { BLUE };
        Ok(Self {
            home,
            ink,
            doc: view::DocumentView::new(),
            updater: updates::Updater::new(&root, ctx),
            sidebar: true,
            file,
            root,
            renderer: Renderer::new(),
            selection: None,
            drag: Drag::None,
            tool,
            last: Pos2::ZERO,
            center: Pos2::ZERO,
            zoom: 1.,
            fit: true,
            color,
            width: 2.4,
            filled: true,
            grid: true,
            theme,
            palette: HashMap::new(),
            dark: false,
            query: String::new(),
            category: None,
            page_tex: None,
            overlay: None,
            redraw: true,
            last_rect: Rect::NOTHING,
            undo: vec![],
            redo: vec![],
            dirty: None,
            status,
            panel: String::new(),
            buffer: String::new(),
            focus: false,
            toolbox: Default::default(),
            logo: texture(ctx, "app", include_bytes!("../../desktop/justrite.png"))?,
            full: false,
            stroke_force: 0.,
            clipboard: None,
            place: None,
        })
    }
    fn items(&self) -> &[Item] {
        &self.file.project.pages[self.file.project.page]
    }
    fn items_mut(&mut self) -> &mut Vec<Item> {
        &mut self.file.project.pages[self.file.project.page]
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.status = Some((s.into(), Instant::now()))
    }
    fn change(&mut self) {
        self.dirty = Some(Instant::now());
        self.redraw = true;
    }
    fn snapshot(&self) -> Snapshot {
        let p = &self.file.project;
        Snapshot {
            items: self.items().to_vec(),
            changes: p.edits.get(&p.source_index(p.page)).cloned(),
        }
    }
    fn record(&mut self, snapshot: Snapshot) {
        self.undo.push(snapshot);
        // Keep an absolute cap as well as a step count. Image payloads are shared.
        let mut remaining = 16usize * 1024 * 1024;
        let mut keep = 0;
        for undo in self.undo.iter().rev().take(60) {
            let Some(left) = remaining.checked_sub(undo.cost()) else {
                break;
            };
            remaining = left;
            keep += 1;
        }
        self.undo.drain(..self.undo.len() - keep.max(1));
        self.redo.clear();
    }
    fn checkpoint(&mut self) {
        self.record(self.snapshot());
    }
    fn undo(&mut self, redo: bool) {
        let old = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(old) = old {
            let p = &mut self.file.project;
            let src = p.source_index(p.page);
            let items = std::mem::replace(&mut p.pages[p.page], old.items);
            let changes = p.edits.remove(&src);
            let need_reload = old.changes != changes;
            if let Some(changes) = old.changes {
                p.edits.insert(src, changes);
            }
            if need_reload {
                self.page_tex = None;
                self.doc.clear_previews();
            }
            let curr = Snapshot { items, changes };
            if redo {
                self.undo.push(curr)
            } else {
                self.redo.push(curr)
            }
            self.clear_selection();
            self.change();
        }
    }
    fn clear_selection(&mut self) {
        self.selection = None;
        self.drag = Drag::None;
    }
    fn save(&mut self) -> bool {
        if let Err(e) = self.file.save() {
            self.notify(format!("Save failed. {e}"));
            return false;
        }
        self.dirty = None;
        true
    }
    fn page(&mut self, next: usize) {
        if next >= self.file.project.pages.len() {
            return;
        }
        self.file.project.page = next;
        self.doc.follow = true;
        self.page_tex = None;
        self.undo.clear();
        self.redo.clear();
        self.fit = true;
        self.clear_selection();
        self.change();
    }
    fn go_home(&mut self) {
        if self.dirty.is_some() && !self.save() {
            return;
        }
        self.panel.clear();
        self.clear_selection();
        self.place = None;
        self.full = false;
        self.page_tex = None;
        self.overlay = None;
        self.undo.clear();
        self.redo.clear();
        self.file = File::blank(&self.root, false);
        self.home.visible = true;
        self.doc = Default::default();
        self.palette.clear();
        self.status = None;
        if let Err(e) = self.home.refresh(&self.root) {
            self.notify(e.to_string())
        }
    }
    fn load(&mut self, path: Option<PathBuf>) {
        if self.dirty.is_some() && !self.save() {
            return;
        }
        let f = match path {
            Some(p) => File::open(&self.root, &p),
            None => {
                let mut f = File::blank(&self.root, false);
                f.project.title = self.home.new_title();
                Ok(f)
            }
        };
        match f {
            Ok(f) => {
                self.home.visible = false;
                self.status = None;
                self.full = false;
                self.file = f;
                self.tool = if self.file.board() {
                    "Select"
                } else {
                    "Pencil"
                }
                .into();
                if !self.ink.exact {
                    self.color = if self.file.board() { INK } else { BLUE };
                }
                self.sidebar = true;
                self.doc = Default::default();
                self.home.release_images();
                self.palette.clear();
                self.panel.clear();
                self.page(self.file.project.page);
                if self.file.project.kind == "pptx" {
                    self.notify("F5 to present from the start   ·   Shift+F5 from here")
                }
            }
            Err(e) => self.notify(format!("{e:#}")),
        }
    }
    fn open(&mut self) {
        if let Some(p) = open_dialog() {
            self.load(Some(p))
        }
    }
    fn export(&mut self, format: &str) {
        self.panel.clear();
        let name = self
            .file
            .project
            .title
            .replace([':', '/', '\\', '*', '?', '"', '<', '>', '|'], "_");
        let extname = if self.file.board() {
            format!("{name}.{format}")
        } else {
            format!("{name} - annotated.{format}")
        };
        if let Some(mut dest) = rfd::FileDialog::new()
            .set_file_name(extname)
            .add_filter(format.to_uppercase(), &[format])
            .save_file()
        {
            if ext(&dest) != format {
                dest.set_extension(format);
            }
            match self
                .file
                .export(format, &self.renderer)
                .and_then(|bytes| atomic(&dest, &bytes))
            {
                Ok(()) => self.notify(format!(
                    "Saved {}",
                    dest.file_name().unwrap_or_default().to_string_lossy()
                )),
                Err(e) => self.notify(format!("{e:#}")),
            }
        }
    }
    fn show(&mut self, panel: &str) {
        self.panel = panel.into();
        self.focus = true;
        self.buffer = match panel {
            "Rename" => self.file.project.title.clone(),
            "Label" => self
                .selection
                .and_then(|i| self.items().get(i))
                .map(|i| i.label.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
    }
    fn id(&self) -> u64 {
        self.items()
            .iter()
            .map(|i| i.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
    fn insert_image(&mut self, path: &Path) -> Result<()> {
        let im = image::open(path)?.thumbnail(2400, 2400);
        let mut data = std::io::Cursor::new(Vec::new());
        im.write_to(&mut data, image::ImageFormat::Png)?;
        let size = vec2(im.width() as f32, im.height() as f32);
        let size = size * (390. / size.x.max(size.y) / self.zoom);
        let mut item = Item::new(
            self.id(),
            "Image",
            self.center - size * 0.5,
            self.center + size * 0.5,
            INK,
        );
        item.image = STANDARD.encode(data.into_inner()).into();
        self.checkpoint();
        self.items_mut().push(item);
        self.selection = Some(self.items().len() - 1);
        self.tool = "Select".into();
        self.change();
        Ok(())
    }
    fn template(&mut self, name: &str, title: &str) {
        self.load(None);
        if !self.panel.is_empty() {
            return;
        }
        self.file.project.title = title.into();
        self.file.project.pages[0] = drawing::template(name);
        self.page(0);
    }
    fn choose(&mut self, tool: &str) {
        self.clear_selection();
        if tool == "Image" {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "webp", "bmp"])
                .pick_file()
                && let Err(e) = self.insert_image(&p)
            {
                self.notify(e.to_string());
            }
        } else {
            self.tool = tool.into();
        }
    }
    fn hit(&self, p: Pos2) -> Option<usize> {
        self.items()
            .iter()
            .rposition(|i| i.hit(p, 7. / self.zoom, self.items()))
    }
    fn anchor(&self, p: Pos2) -> u64 {
        self.items()
            .iter()
            .rev()
            .find(|i| {
                !i.free()
                    && !i.line()
                    && i.kind != "Text"
                    && i.rect().expand(12. / self.zoom).contains(p)
            })
            .map_or(0, |i| i.id)
    }
    fn remove(&mut self, idx: usize) {
        let id = self.items()[idx].id;
        let lines: Vec<_> = self
            .items()
            .iter()
            .enumerate()
            .filter(|(_, i)| i.from == id || i.to == id)
            .map(|(k, i)| (k, i.endpoints(self.items())))
            .collect();
        for (k, (a, b)) in lines {
            let line = &mut self.items_mut()[k];
            if line.from == id {
                line.a = a;
                line.from = 0
            }
            if line.to == id {
                line.b = b;
                line.to = 0
            }
        }
        self.items_mut().remove(idx);
        self.selection = None;
        self.change();
    }
    fn delete(&mut self) {
        if let Some(i) = self.selection {
            self.checkpoint();
            self.remove(i)
        }
    }
    fn duplicate(&mut self, mut i: Item) {
        if i.line() {
            (i.a, i.b) = i.endpoints(self.items());
        }
        i.id = self.id();
        i.from = 0;
        i.to = 0;
        i.translate(vec2(26., 26.));
        self.checkpoint();
        self.items_mut().push(i);
        self.selection = Some(self.items().len() - 1);
        self.change();
    }
    fn pointer_down(&mut self, p: Pos2, pan: bool) {
        if pan || self.tool == "Pan" {
            self.drag = Drag::Pan;
            return;
        }
        if self.tool == "Select" {
            if let Some(k) = self.selection {
                let i = &self.items()[k];
                let handle = if i.line() {
                    i.endpoints(self.items()).1
                } else {
                    i.rect().max
                };
                if !i.free() && handle.distance(p) * self.zoom < 12. {
                    self.checkpoint();
                    self.drag = Drag::Resize(k);
                    return;
                }
            }
            self.selection = self.hit(p);
            if let Some(k) = self.selection {
                self.checkpoint();
                self.drag = Drag::Move(k, self.items()[k].a);
            }
            return;
        }
        self.checkpoint();
        self.selection = None;
        if self.tool == "Erase" {
            self.drag = Drag::Erase;
            if let Some(idx) = self.hit(p) {
                self.remove(idx)
            }
            return;
        }
        let mut item = Item::new(self.id(), &self.tool, p, p, self.color);
        item.exact_color = self.ink.exact;
        item.width = self.width / self.zoom.clamp(0.42, 1.4);
        if item.line() {
            item.from = self.anchor(p);
        }
        if item.free() {
            item.append(p, self.stroke_force)
        }
        if self.filled && self.file.board() && shapes::symbol(&self.tool).is_some() {
            item.fill = item.tint()
        }
        if self.tool == "Note" && !self.ink.exact {
            item.fill = 0xffedaa;
            item.color = drawing::ORANGE;
        }
        if self.tool == "Highlight" && self.color == INK && !self.ink.exact {
            item.color = 0xffd52d;
        }
        if self.tool == "Redact" {
            item.fill = 1;
            item.color = 1;
        }
        let k = self.items().len();
        self.items_mut().push(item);
        self.drag = Drag::Draw(k);
        self.change();
    }
    fn pointer_move(&mut self, p: Pos2, delta: Vec2, shift: bool) {
        match self.drag {
            Drag::Pan => {
                self.center -= delta;
                self.redraw = true;
                return;
            }
            Drag::Move(i, _) => {
                if delta.length_sq() == 0. {
                    return;
                }
                let (a, b) = self.items()[i].endpoints(self.items());
                let item = &mut self.items_mut()[i];
                if item.line() {
                    item.from = 0;
                    item.to = 0;
                    item.a = a;
                    item.b = b;
                }
                item.translate(delta);
            }
            Drag::Resize(i) | Drag::Draw(i) => {
                let f = self.stroke_force;
                let id = if self.items()[i].line() {
                    self.anchor(p)
                } else {
                    0
                };
                let item = &mut self.items_mut()[i];
                if item.free() {
                    item.append(p, f)
                } else {
                    item.b = p;
                    if item.line() {
                        if id != item.from {
                            item.to = id
                        } else {
                            item.to = 0
                        }
                    }
                    if shift {
                        let d = p - item.a;
                        if item.line() {
                            if d.x.abs() > d.y.abs() {
                                item.b.y = item.a.y
                            } else {
                                item.b.x = item.a.x
                            }
                        } else {
                            let l = d.x.abs().max(d.y.abs());
                            item.b = item.a + vec2(d.x.signum() * l, d.y.signum() * l);
                        }
                    }
                }
            }
            Drag::Erase => {
                if let Some(i) = self.hit(p) {
                    self.remove(i)
                }
                return;
            }
            Drag::None => return,
        }
        self.change();
    }
    fn drop_target(&self) -> Option<(usize, connect::Target)> {
        let k = match self.drag {
            Drag::Draw(k) => k,
            Drag::Move(k, start) if self.items().get(k)?.a.distance(start) * self.zoom > 2. => k,
            _ => return None,
        };
        let item = self.items().get(k)?;
        if shapes::symbol(&item.kind).is_none() || item.kind == "Frame" {
            return None;
        }
        connect::target(self.items(), item.id, item.rect(), self.zoom).map(|hit| (k, hit))
    }
    fn end(&mut self, attach: bool) {
        let mut default_size = false;
        if let Drag::Draw(k) = self.drag {
            let zoom = self.zoom;
            let item = &mut self.items_mut()[k];
            if !item.free() {
                if item.a.distance(item.b) * zoom < 7. {
                    default_size = true;
                    let size = match item.kind.as_str() {
                        "Text" => vec2(190., 28.),
                        "Note" => vec2(165., 130.),
                        "Ellipse" | "Node" | "Connector" => vec2(100., 100.),
                        "Line" | "Arrow" | "Elbow" | "Dashed" => vec2(125., 0.),
                        _ => vec2(146., 96.),
                    } / zoom;
                    if !item.line() {
                        item.a -= size * 0.5;
                    }
                    item.b = item.a + size;
                }
                if !item.line() {
                    let r = item.rect();
                    item.a = r.min;
                    item.b = r.max;
                }
                let label = matches!(item.kind.as_str(), "Text" | "Note");
                self.selection = Some(k);
                self.tool = "Select".into();
                if label {
                    self.show("Label");
                }
                self.change();
            }
        }
        if attach && let Some((node, hit)) = self.drop_target() {
            let next = self.id();
            let zoom = self.zoom;
            hit.connect(self.items_mut(), node, default_size, zoom, next);
            self.change();
        }
        self.drag = Drag::None;
    }
    fn keys(&mut self, ctx: &Context) {
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::Escape) {
            if !self.panel.is_empty() {
                self.panel.clear()
            } else if self.home.visible {
                self.home.escape()
            } else if self.doc.show.is_some() {
                self.stop_show(ctx);
            } else if self.full {
                self.fit = true;
                self.full = false
            } else {
                self.choose("Select");
            }
            return;
        }
        if !self.panel.is_empty() || ctx.wants_keyboard_input() {
            return;
        }
        if self.doc.show.is_some() {
            self.show_keys(ctx);
            return;
        }
        let modifiers = ctx.input(|i| {
            i.events
                .iter()
                .find_map(|e| match e {
                    egui::Event::Key {
                        pressed: true,
                        modifiers,
                        ..
                    } => Some(*modifiers),
                    _ => None,
                })
                .unwrap_or(i.modifiers)
        });
        if modifiers.command {
            if key(Key::O) {
                self.open()
            }
            if key(Key::N) {
                self.load(None)
            }
            if key(Key::K) {
                if !self.home.visible {
                    self.go_home();
                }
                self.home.search_focus = true;
            }
            if self.home.visible {
                return;
            }
            if key(Key::E) && !self.file.board() {
                self.edit_text();
                return;
            }
            if key(Key::W) {
                self.go_home();
                return;
            }
            if key(Key::S) {
                if modifiers.shift {
                    self.show("Save as")
                } else if self.save() {
                    self.notify("Saved in your local workspace")
                }
            }
            if key(Key::Z) {
                self.undo(modifiers.shift)
            }
            if key(Key::Y) {
                self.undo(true)
            }
            if key(Key::D)
                && let Some(i) = self.selection
            {
                self.duplicate(self.items()[i].clone())
            }
            if key(Key::C)
                && let Some(i) = self.selection
            {
                self.clipboard = Some(self.items()[i].clone())
            }
            if key(Key::V)
                && let Some(item) = self.clipboard.clone()
            {
                self.duplicate(item)
            }
            if key(Key::Num0) {
                self.fit = true
            }
            return;
        }
        if self.home.visible {
            return;
        }
        if key(Key::Delete) || key(Key::Backspace) {
            self.delete()
        }
        if !self.file.board() && (key(Key::F5) || key(Key::F11)) {
            self.present(ctx, key(Key::F5) && !modifiers.shift);
            return;
        }
        if key(Key::F11) {
            self.full = !self.full;
            self.fit = true;
        }
        if key(Key::Enter) && self.selection.is_some() {
            self.show("Label")
        }
        for (k, t) in [
            (Key::V, "Select"),
            (Key::H, "Pan"),
            (Key::P, "Pencil"),
            (Key::E, "Erase"),
            (Key::R, "Rectangle"),
            (Key::O, "Ellipse"),
            (Key::A, "Arrow"),
            (Key::L, "Line"),
            (Key::T, "Text"),
            (Key::M, "Highlight"),
            (Key::S, "Note"),
        ] {
            if key(k) {
                self.choose(t);
            }
        }
        if !self.file.board() {
            let n = self.file.project.page;
            if key(Key::ArrowRight) || key(Key::PageDown) {
                self.page(n + 1)
            }
            if n > 0 && (key(Key::ArrowLeft) || key(Key::PageUp)) {
                self.page(n - 1)
            }
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty.is_some() && !self.save() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.panel.is_empty()
            && self.doc.show.is_none()
            && let Some(file) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            if matches!(ext(&file).as_str(), "png" | "jpeg" | "jpg" | "webp" | "bmp") {
                if self.home.visible {
                    self.load(None);
                    self.center = pos2(540., 340.);
                    self.zoom = 1.;
                }
                if let Err(e) = self.insert_image(&file) {
                    self.notify(e.to_string())
                }
            } else {
                self.load(Some(file))
            }
        }
        let dark = ctx.style().visuals.dark_mode;
        if dark != self.dark {
            self.dark = dark;
            self.palette.clear();
            self.redraw = true;
        }
        if let Some(note) = self.updater.poll()
            && self.doc.show.is_none()
            && self.panel.is_empty()
        {
            self.notify(note);
        }
        self.keys(ctx);
        if let Some(start) = self.dirty {
            if start.elapsed() > Duration::from_millis(650) && matches!(self.drag, Drag::None) {
                self.save();
            }
            ctx.request_repaint_after(Duration::from_millis(700));
        }
        self.view(ctx);
        if !self.home.visible && (self.redraw || self.fit) {
            ctx.request_repaint();
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty.is_some() {
            self.save();
        }
    }
}

mod diagnostics;
pub use diagnostics::diagnostics;
