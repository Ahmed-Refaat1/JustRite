use super::shapes::{LIBRARY, symbol};
use anyhow::{Context, Result, ensure};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use std::fmt::Write;
pub const INK: u32 = 0x253450;
pub const BLUE: u32 = 0x3367e8;
pub const TEAL: u32 = 0x008778;
pub const VIOLET: u32 = 0x8051cc;
pub const ORANGE: u32 = 0xe48023;
pub const RED: u32 = 0xdd425d;
pub const CONNECTORS: &[&str] = &[
    "Arrow",
    "Line",
    "Elbow",
    "Dashed",
    "Two-way",
    "Inheritance",
    "Composition",
    "Aggregation",
    "One-to-many",
];
pub const PALETTE: [u32; 6] = [INK, BLUE, TEAL, VIOLET, ORANGE, RED];
pub fn tint(c: u32) -> u32 {
    match c {
        BLUE => 0xdceaff,
        TEAL => 0xd1f5e8,
        VIOLET => 0xebe1ff,
        ORANGE => 0xffebce,
        RED => 0xffdce5,
        _ => 0xe7edf6,
    }
}
fn mix(color: u32, base: u32, percent: u32) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| ((((color >> shift) & 255) * percent + base * (100 - percent)) / 100) << shift)
        .sum()
}
pub fn display(c: u32, dark: bool) -> u32 {
    if !dark {
        return c;
    }
    match c {
        INK => 0xe2e9fc,
        BLUE => 0x8bb2ff,
        TEAL => 0x65dfcc,
        VIOLET => 0xc7a4ff,
        ORANGE => 0xffbe78,
        RED => 0xff90a4,
        0xdceaff => 0x1f3962,
        0xd1f5e8 => 0x173f42,
        0xebe1ff => 0x382d57,
        0xffebce => 0x493729,
        0xffdce5 => 0x532e42,
        0xe7edf6 => 0x283349,
        _ => c,
    }
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub struct Renderer {
    opt: usvg::Options<'static>,
}
impl Renderer {
    pub fn new() -> Self {
        let mut opt = usvg::Options {
            font_family: "Inter".to_string(),
            ..Default::default()
        };
        static FONTS: std::sync::OnceLock<std::sync::Arc<usvg::fontdb::Database>> =
            std::sync::OnceLock::new();
        opt.fontdb = FONTS
            .get_or_init(|| {
                let mut db = usvg::fontdb::Database::new();
                db.load_font_data(include_bytes!("../../desktop/fonts/Inter.ttf").to_vec());
                db.load_font_data(include_bytes!("../../desktop/fonts/Caveat.ttf").to_vec());
                db.load_system_fonts();
                db.set_sans_serif_family("Inter");
                std::sync::Arc::new(db)
            })
            .clone();
        Self { opt }
    }
    pub fn raster(&self, svg: &str, w: u32, h: u32) -> Result<tiny_skia::Pixmap> {
        ensure!(
            w > 0 && h > 0 && w as u64 * h as u64 <= 36_000_000,
            "The image is too large"
        );
        let tree = usvg::Tree::from_str(svg, &self.opt)?;
        let mut map = tiny_skia::Pixmap::new(w, h).context("Invalid image dimensions")?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(
                w as f32 / tree.size().width(),
                h as f32 / tree.size().height(),
            ),
            &mut map.as_mut(),
        );
        Ok(map)
    }
    pub fn png(&self, svg: &str, w: u32, h: u32) -> Result<Vec<u8>> {
        Ok(self.raster(svg, w, h)?.encode_png()?)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Item {
    pub id: u64,
    pub kind: String,
    pub a: Pos2,
    pub b: Pos2,
    pub color: u32,
    /// User-specified RGB is literal even if it equals a theme swatch.
    #[serde(default)]
    pub exact_color: bool,
    pub fill: u32,
    pub width: f32,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub points: Vec<Pos2>,
    #[serde(default)]
    pub pressure: Vec<f32>,
    #[serde(default)]
    pub from: u64,
    #[serde(default)]
    pub to: u64,
    #[serde(default)]
    pub image: std::sync::Arc<str>,
}
impl Item {
    pub fn new(id: u64, kind: &str, a: Pos2, b: Pos2, color: u32) -> Self {
        Self {
            id,
            kind: kind.into(),
            a,
            b,
            color,
            exact_color: false,
            fill: 0,
            width: 2.3,
            label: String::new(),
            points: vec![],
            pressure: vec![],
            from: 0,
            to: 0,
            image: "".into(),
        }
    }
    pub fn tint(&self) -> u32 {
        if self.exact_color {
            mix(self.color, 255, 17)
        } else {
            tint(self.color)
        }
    }
    pub fn line(&self) -> bool {
        CONNECTORS.contains(&self.kind.as_str())
    }
    pub fn free(&self) -> bool {
        matches!(self.kind.as_str(), "Pencil" | "Highlight")
    }
    pub fn outside(&self) -> bool {
        symbol(&self.kind).is_some_and(|s| {
            matches!(s.group, 0 | 2 | 4 | 5 | 7 | 8)
                || (s.group == 3
                    && !matches!(
                        s.name,
                        "Use case" | "State" | "Class" | "Entity" | "Attribute" | "Relationship"
                    ))
        })
    }
    pub fn rect(&self) -> Rect {
        Rect::from_two_pos(self.a, self.b)
    }
    pub fn translate(&mut self, d: Vec2) {
        self.a += d;
        self.b += d;
        for p in &mut self.points {
            *p += d;
        }
    }
    pub fn append(&mut self, p: Pos2, pressure: f32) {
        if self
            .points
            .last()
            .is_some_and(|last| last.distance(p) < 0.65)
        {
            return;
        }
        self.points.push(p);
        self.pressure.push(pressure);
        let r = self.rect().union(Rect::from_center_size(p, Vec2::ZERO));
        self.a = r.min;
        self.b = r.max;
    }
    fn caption_height(&self) -> f32 {
        if !self.label.is_empty() && self.outside() {
            33. + 12. * self.label.lines().count().saturating_sub(1) as f32
        } else {
            0.
        }
    }
    pub fn endpoints(&self, items: &[Self]) -> (Pos2, Pos2) {
        let get = |id| {
            if id == 0 {
                return None;
            }
            items.iter().find(|i| i.id == id && !i.line())
        };
        let (a, b) = (get(self.from), get(self.to));
        let edge = |node: &Item, p: Pos2| {
            let r = node.rect();
            let c = r.center();
            let d = p - c;
            // The caption sits below the silhouette. Keep vertical links out
            // of its text without shifting horizontal links off the centre.
            let height = r.height() * 0.5 + if d.y > 0. { node.caption_height() } else { 0. };
            let k = (d.x.abs() / (r.width() * 0.5).max(0.5))
                .max(d.y.abs() / height.max(0.5))
                .max(0.0001);
            c + d / k + d.normalized() * 5.
        };
        let start = a.map_or(self.a, |i| i.rect().center());
        let end = b.map_or(self.b, |i| i.rect().center());
        let bend = pos2(end.x, start.y);
        let elbow = self.kind == "Elbow"
            && (end.x - start.x).abs() > a.map_or(1., |i| i.rect().width() * 0.5 + 5.)
            && (end.y - start.y).abs()
                > b.map_or(1., |i| i.rect().height() * 0.5 + 5. + i.caption_height());
        (
            a.map(|node| edge(node, if elbow { bend } else { end }))
                .unwrap_or(self.a),
            b.map(|node| edge(node, if elbow { bend } else { start }))
                .unwrap_or(self.b),
        )
    }
    pub fn visible_rect(&self, items: &[Self]) -> Rect {
        if self.line() {
            let (a, b) = self.endpoints(items);
            return Rect::from_two_pos(a, b);
        }
        let mut r = self.rect();
        r.max.y += self.caption_height();
        r
    }
    pub fn hit(&self, p: Pos2, tol: f32, items: &[Self]) -> bool {
        fn dist(a: Pos2, b: Pos2, p: Pos2) -> f32 {
            let d = b - a;
            a.distance(p - d * ((p - a).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.))
        }
        if self.line() {
            let (a, b) = self.endpoints(items);
            if self.kind == "Elbow" {
                let c = pos2(b.x, a.y);
                return dist(a, c, p).min(dist(c, b, p)) < tol;
            }
            return dist(a, b, p) < tol;
        }
        if self.free() {
            return self.points.first().is_some_and(|a| a.distance(p) < tol)
                || self
                    .points
                    .windows(2)
                    .any(|s| dist(s[0], s[1], p) < tol + self.width);
        }
        self.visible_rect(items).expand(tol * 0.45).contains(p)
    }
}
pub fn bounds(items: &[Item]) -> Rect {
    if items.is_empty() {
        return Rect::from_min_size(Pos2::ZERO, vec2(1080., 680.));
    }
    items
        .iter()
        .fold(Rect::NOTHING, |r, i| r.union(i.visible_rect(items)))
        .expand(40.)
}
pub fn root(r: Rect) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="{} {} {} {}" stroke-linecap="round" stroke-linejoin="round">"#,
        r.width().max(1.),
        r.height().max(1.),
        r.min.x,
        r.min.y,
        r.width().max(1.),
        r.height().max(1.)
    )
}
fn noise(n: u64) -> f32 {
    let x = n.wrapping_add(3241).wrapping_mul(0x9e3779b97f4a7c15);
    (((x ^ (x >> 27)).wrapping_mul(0x2545f4914f6cdd1d) >> 40) as f32 / 8388608.) - 1.
}
// Convert the small path vocabulary to document coordinates. Each edge bows
// independently, with a stable second pass, so zooming never changes a sketch.
fn outline(path: &str, r: Rect, seed: u64) -> String {
    let mut out = String::new();
    let mut prev = Pos2::ZERO;
    let mut start = prev;
    let mut seq = path.split_whitespace();
    let amp = (r.width().min(r.height()) * 0.021).clamp(0.2, 2.4);
    let mut turn = seed.wrapping_mul(991);
    while let Some(tok) = seq.next() {
        let op = tok.as_bytes()[0] as char;
        let mut read = |x: &str| {
            turn = turn.wrapping_add(2);
            let y = seq.next().unwrap().parse::<f32>().unwrap();
            r.min
                + vec2(
                    x.parse::<f32>().unwrap() * r.width() / 160. + noise(turn) * amp * 0.42,
                    y * r.height() / 100. + noise(turn.wrapping_add(1)) * amp * 0.42,
                )
        };
        if op == 'Z' {
            out.push('Z');
            prev = start;
            continue;
        }
        let p = read(&tok[1..]);
        let mut last = p;
        if op == 'L' {
            let d = p - prev;
            let m = prev + d * 0.53 + d.normalized().rot90() * noise(turn.wrapping_add(5)) * amp;
            let _ = write!(out, "Q{:.2} {:.2} {:.2} {:.2} ", m.x, m.y, p.x, p.y);
        } else {
            let _ = write!(out, "{op}{:.2} {:.2} ", p.x, p.y);
            if op == 'M' {
                start = p
            }
            for _ in 0..match op {
                'Q' => 1,
                'C' => 2,
                _ => 0,
            } {
                let x = seq.next().unwrap().parse::<f32>().unwrap();
                let y = seq.next().unwrap().parse::<f32>().unwrap();
                last = r.min + vec2(x * r.width() / 160., y * r.height() / 100.);
                let _ = write!(out, "{:.2} {:.2} ", last.x, last.y);
            }
        }
        prev = last;
    }
    out
}
fn ink(out: &mut String, i: &Item, c: u32) {
    let n = i.points.len();
    if n == 0 {
        return;
    }
    let hi = i.kind == "Highlight";
    let w = if hi { i.width * 7. } else { i.width };
    let _ = write!(
        out,
        r##"<g stroke="#{c:06x}" fill="none" opacity="{}">"##,
        if hi { 0.37 } else { 0.88 }
    );
    if n == 1 {
        let p = i.points[0];
        let _ = write!(
            out,
            r#"<path stroke-width="{w}" d="M{} {} l0.05 0"/>"#,
            p.x, p.y
        );
    }
    if hi {
        let _ = write!(out, r#"<polyline stroke-width="{w}" points=""#);
        for p in &i.points {
            let _ = write!(out, "{:.1},{:.1} ", p.x, p.y);
        }
        out.push_str("\"/>");
    } else {
        // Pressure from a stylus, or a tapered, speed-sensitive line for a mouse.
        let mut low = Vec::with_capacity(n);
        let mut high = Vec::with_capacity(n);
        let mut grain = String::new();
        let mut smoothed = 0.7;
        for (idx, p) in i.points.iter().enumerate() {
            let before = i.points[idx.saturating_sub(1)];
            let after = i.points[(idx + 1).min(n - 1)];
            let normal = (after - before).normalized().rot90();
            let pressure = i.pressure.get(idx).copied().unwrap_or(0.);
            let t = if pressure > 0. {
                0.4 + pressure * 1.15
            } else {
                (1.2 - before.distance(after) * 0.016).clamp(0.55, 1.12)
            };
            smoothed = smoothed * 0.65 + t * 0.35;
            let taper = ((idx + 1).min(n - idx) as f32 / 5.).clamp(0.42, 1.);
            let m = normal * (w * 0.52 * smoothed * taper);
            low.push(*p - m);
            high.push(*p + m);
            let g = *p + normal * w * (0.48 + 0.23 * noise(idx as u64));
            let _ = write!(grain, "{:.2},{:.2} ", g.x, g.y);
        }
        let _ = write!(out, r##"<polygon fill="#{c:06x}" stroke="none" points=""##);
        for p in low.into_iter().chain(high.into_iter().rev()) {
            let _ = write!(out, "{:.2},{:.2} ", p.x, p.y);
        }
        let _ = write!(
            out,
            r#""/><polyline points="{grain}" stroke-width="{}" opacity="0.45"/>"#,
            w * 0.31
        );
    }
    out.push_str("</g>");
}
pub fn svg(items: &[Item], area: Rect, dark: bool, white: bool) -> String {
    let mut out = root(area);
    if white {
        let _ = write!(
            out,
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="white"/>"#,
            area.min.x,
            area.min.y,
            area.width(),
            area.height()
        );
    }
    for i in items
        .iter()
        .filter(|i| i.kind != "Redact")
        .chain(items.iter().filter(|i| i.kind == "Redact"))
    {
        if !i.visible_rect(items).expand(35.).intersects(area) {
            continue;
        }
        let c = display(i.color, dark && !i.exact_color);
        let r = i.rect();
        let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
        let sw = i.width.clamp(0.4, 24.);
        let mut labelpos = r.center();
        if i.free() {
            ink(&mut out, i, c);
            continue;
        }
        if i.line() {
            let (a, b) = i.endpoints(items);
            let m = pos2(b.x, a.y);
            let bend = if i.kind == "Elbow" {
                format!("L{} {}", m.x, m.y)
            } else {
                String::new()
            };
            let dashed = if i.kind == "Dashed" {
                r#"stroke-dasharray="8 7""#
            } else {
                ""
            };
            let delta = (b - a).normalized();
            let tail = if matches!(i.kind.as_str(), "Composition" | "Aggregation") {
                a + delta * (16. + sw * 2.)
            } else {
                a
            };
            let head = if i.kind == "Inheritance" {
                b - delta * (9. + 2. * sw)
            } else {
                b
            };
            let _ = write!(
                out,
                r##"<path stroke="#{c:06x}" stroke-width="{sw}" {dashed} fill="none" d="M{} {} {bend} L{} {}"/>"##,
                tail.x, tail.y, head.x, head.y
            );
            if !matches!(i.kind.as_str(), "Line" | "Composition" | "Aggregation") {
                let v = (if i.kind == "Elbow" && b.distance(m) > 0.5 {
                    m
                } else {
                    a
                } - b)
                    .normalized()
                    * (9. + 2. * sw);
                let wing = v.rot90() * 0.48;
                let fl = b + v + wing;
                let fr = b + v - wing;
                let close = if i.kind == "Inheritance" { "Z" } else { "" };
                if i.kind != "One-to-many" {
                    let _ = write!(
                        out,
                        r##"<path stroke="#{c:06x}" stroke-width="{sw}" fill="none" d="M{} {} L{} {} L{} {} {close}"/>"##,
                        fl.x, fl.y, b.x, b.y, fr.x, fr.y
                    );
                }
                if i.kind == "Two-way" {
                    let l = a - v + wing;
                    let r = a - v - wing;
                    let _ = write!(
                        out,
                        r##"<path stroke="#{c:06x}" stroke-width="{sw}" fill="none" d="M{} {} L{} {} L{} {}"/>"##,
                        l.x, l.y, a.x, a.y, r.x, r.y
                    );
                }
                if i.kind == "One-to-many" {
                    let p = b + wing;
                    let q = b - wing;
                    let fork = b + v;
                    let l = a - v + wing;
                    let r = a - v - wing;
                    let _ = write!(
                        out,
                        r##"<path stroke="#{c:06x}" stroke-width="{sw}" fill="none" d="M{} {} L{} {} L{} {} M{} {} L{} {}"/>"##,
                        p.x, p.y, fork.x, fork.y, q.x, q.y, l.x, l.y, r.x, r.y
                    );
                }
            }
            if matches!(i.kind.as_str(), "Composition" | "Aggregation") {
                let v = (b - a).normalized() * (8. + sw);
                let wing = v.rot90() * 0.67;
                let p = a + v + wing;
                let q = a + v - wing;
                let end = a + v * 2.;
                let fill = if i.kind == "Composition" {
                    format!("#{c:06x}")
                } else {
                    "none".into()
                };
                let _ = write!(
                    out,
                    r##"<path stroke="#{c:06x}" stroke-width="{sw}" fill="{fill}" d="M{} {} L{} {} L{} {} L{} {} Z"/>"##,
                    a.x, a.y, p.x, p.y, end.x, end.y, q.x, q.y
                );
            }
            labelpos = a + (b - a) * 0.5 - vec2(0., 17.);
        } else if i.kind == "Redact" {
            let _ = write!(
                out,
                r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="black"/>"#
            );
            continue;
        } else if i.kind == "Image" {
            if i.image
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b"+/=".contains(&v))
            {
                let _ = write!(
                    out,
                    r#"<image x="{x}" y="{y}" width="{w}" height="{h}" xlink:href="data:image/png;base64,{}"/>"#,
                    i.image
                );
            }
        } else if let Some(s) = symbol(&i.kind) {
            let fill = if i.fill == 0 {
                "none".to_string()
            } else {
                format!(
                    "#{:06x}",
                    if dark && i.exact_color {
                        mix(i.color, 20, 22)
                    } else {
                        display(i.fill, dark)
                    }
                )
            };
            let path = outline(s.path, r, i.id);
            let _ = write!(
                out,
                r##"<path d="{path}" stroke="#{c:06x}" stroke-width="{sw}" fill="{fill}"/>"##
            );
            if w > 55. {
                let over = outline(s.path, r, i.id.wrapping_add(77));
                let _ = write!(
                    out,
                    r##"<path d="{over}" stroke="#{c:06x}" stroke-width="{}" opacity="0.46" fill="none"/>"##,
                    sw * 0.58
                );
            }
        }
        if !i.label.is_empty() {
            let outside = i.outside();
            let font = if i.kind == "Text" {
                h.clamp(12., 110.)
            } else if i.kind == "Note" {
                (w / 8.).clamp(13., 55.).min(h * 0.29)
            } else if outside {
                23.
            } else {
                (w / 5.).clamp(15., 25.)
            };
            if outside {
                labelpos.y = r.bottom() + 18.;
            }
            if matches!(i.kind.as_str(), "Class" | "Entity" | "Frame" | "Package") {
                labelpos.y = y + h * 0.16
            }
            let lines = i.label.lines().count() as f32;
            let text_color = if i.kind == "Text" {
                c
            } else if i.kind == "Note" && i.fill == 0xffedaa {
                INK
            } else {
                display(INK, dark)
            };
            for (k, line) in i.label.lines().enumerate() {
                let y = if matches!(i.kind.as_str(), "Class" | "Entity") && lines <= 3. {
                    y + h * (k as f32 + 0.5) / 3. + font * 0.31
                } else {
                    labelpos.y + font * (0.31 + (k as f32 - (lines - 1.) * 0.5) * 1.04)
                };
                let _ = write!(
                    out,
                    r##"<text x="{}" y="{y}" text-anchor="middle" font-family="Caveat, Caveat SemiBold, Inter, sans-serif" font-size="{font}" fill="#{text_color:06x}">{}</text>"##,
                    labelpos.x,
                    esc(line)
                );
            }
        }
    }
    out.push_str("</svg>");
    out
}
pub fn palette_item(index: usize, dark: bool) -> String {
    let name = LIBRARY[index].name;
    let mut i = Item::new(1, name, pos2(4., 4.), pos2(77., 50.), INK);
    i.width = 2.65;
    svg(
        &[i],
        Rect::from_min_size(Pos2::ZERO, vec2(81., 54.)),
        dark,
        false,
    )
}
pub fn sample() -> Vec<Item> {
    let mut out = vec![];
    for (kind, x, y, w, h, c, label) in [
        ("Text", 10., 0., 380., 42., INK, "How a request travels"),
        ("Browser", 36., 222., 124., 86., BLUE, "Web app"),
        ("Balancer", 251., 212., 145., 104., VIOLET, "Load balancer"),
        ("Server", 494., 96., 142., 92., BLUE, "API server 1"),
        ("Server", 494., 343., 142., 92., BLUE, "API server 2"),
        ("Database", 762., 93., 150., 102., TEAL, "Database"),
        ("Cache", 759., 337., 151., 105., ORANGE, "Cache"),
        (
            "Note",
            190.,
            423.,
            196.,
            121.,
            ORANGE,
            "What happens on\na cache miss?",
        ),
    ] {
        let mut i = Item::new(
            out.len() as u64 + 1,
            kind,
            pos2(x, y),
            pos2(x + w, y + h),
            c,
        );
        if kind != "Text" {
            i.fill = if kind == "Note" { 0xffedaa } else { tint(c) };
        }
        i.label = label.into();
        out.push(i);
    }
    for (a, b) in [(2, 3), (3, 4), (3, 5), (4, 6), (5, 7)] {
        let mut i = Item::new(out.len() as u64 + 1, "Arrow", Pos2::ZERO, Pos2::ZERO, INK);
        i.from = a;
        i.to = b;
        out.push(i)
    }
    out
}

/// Native starter boards.
pub fn template(name: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut add =
        |kind: &str, x: f32, y: f32, w: f32, h: f32, label: &str, color: u32, fill: u32| {
            let mut i = Item::new(
                items.len() as u64 + 1,
                kind,
                pos2(x, y),
                pos2(x + w, y + h),
                color,
            );
            i.fill = fill;
            i.label = label.to_owned();
            items.push(i);
        };
    match name {
        "brainstorm" => {
            add(
                "Ellipse",
                280.,
                180.,
                280.,
                154.,
                "Big idea",
                BLUE,
                tint(BLUE),
            );
            for (x, y, t) in [
                (20., 20., "Who is it for?"),
                (642., 20., "What will\nwe build?"),
                (20., 340., "What could\ngo wrong?"),
                (642., 340., "Next steps"),
            ] {
                add("Note", x, y, 178., 146., t, ORANGE, 0xffedaa);
            }
            for to in 2..6 {
                let mut arrow =
                    Item::new(items.len() as u64 + 1, "Arrow", Pos2::ZERO, Pos2::ZERO, INK);
                arrow.from = 1;
                arrow.to = to;
                items.push(arrow);
            }
        }
        "wireframe" => {
            for (k, title) in ["Browse", "Review", "Confirmed"].into_iter().enumerate() {
                let x = 300. * k as f32;
                add("Rounded", x, 0., 192., 370., "", INK, 0);
                add("Line", x + 70., 18., 52., 0., "", INK, 0);
                add("Text", x + 16., 32., 160., 25., title, INK, 0);
                if k == 0 {
                    add("Rectangle", x + 22., 76., 145., 100., "", BLUE, tint(BLUE));
                    add("Line", x + 22., 76., 145., 100., "", BLUE, 0);
                    add("Line", x + 167., 76., -145., 100., "", BLUE, 0);
                    for y in [208., 232., 256.] {
                        add("Line", x + 22., y, 127., 0., "", INK, 0)
                    }
                } else if k == 1 {
                    for j in 0..3 {
                        let y = 82. + j as f32 * 70.;
                        add("Rectangle", x + 24., y, 50., 48., "", VIOLET, tint(VIOLET));
                        add("Line", x + 88., y + 14., 74., 0., "", INK, 0);
                        add("Line", x + 88., y + 34., 56., 0., "", INK, 0);
                    }
                } else {
                    add("Ellipse", x + 46., 110., 100., 100., "", TEAL, tint(TEAL));
                    add("Line", x + 68., 160., 20., 18., "", TEAL, 0);
                    add("Line", x + 88., 178., 34., -44., "", TEAL, 0);
                }
                add(
                    "Rounded",
                    x + 24.,
                    303.,
                    144.,
                    40.,
                    ["Choose", "Confirm", "Done"][k],
                    BLUE,
                    tint(BLUE),
                );
                if k < 2 {
                    add("Arrow", x + 210., 165., 70., 0., "", INK, 0);
                }
            }
        }
        "retro" | "kanban" => {
            let titles = if name == "retro" {
                ["Went well", "Could improve", "Action items"]
            } else {
                ["To do", "In progress", "Done"]
            };
            for (i, title) in titles.into_iter().enumerate() {
                let x = i as f32 * 286.;
                add(
                    "Frame",
                    x,
                    0.,
                    260.,
                    430.,
                    title,
                    [BLUE, VIOLET, TEAL][i],
                    0,
                );
                add(
                    "Note",
                    x + 36.,
                    125.,
                    188.,
                    116.,
                    "Add an idea",
                    ORANGE,
                    0xffedaa,
                );
                add(
                    "Note",
                    x + 36.,
                    272.,
                    188.,
                    116.,
                    "Double-click\nto edit",
                    ORANGE,
                    0xffedaa,
                );
            }
        }
        _ => return sample(),
    }
    items
}
