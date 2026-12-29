//! Exact sRGB colors and an on-canvas pen with its tip at the pointer.
use super::*;
use egui::{
    Mesh, Painter, Shape,
    ecolor::{hsv_from_rgb, rgb_from_hsv},
};
use std::f32::consts::TAU;

pub(in crate::studio) struct Ink {
    pub(in crate::studio) exact: bool,
    current: u32,
    hex: String,
    hsv: (f32, f32, f32),
    recent: Vec<u32>,
}
fn parse_hex(text: &str) -> Option<u32> {
    let s = text.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if !s.bytes().all(|x| x.is_ascii_hexdigit()) {
        return None;
    }
    match s.len() {
        6 => u32::from_str_radix(s, 16).ok(),
        3 => u32::from_str_radix(&s.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}
fn color_value([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}
fn hsv_color(hsv: (f32, f32, f32)) -> Color32 {
    let [r, g, b] = rgb_from_hsv(hsv).map(|x| (x * 255.).round() as u8);
    Color32::from_rgb(r, g, b)
}
impl Ink {
    pub(in crate::studio) fn new(root: &Path) -> Self {
        let recent = fs::read_to_string(root.join("recent-colors"))
            .unwrap_or_default()
            .lines()
            .filter_map(parse_hex)
            .take(9)
            .collect();
        Self {
            exact: false,
            current: 0,
            hex: String::new(),
            hsv: (0., 0., 0.),
            recent,
        }
    }
    fn set(&mut self, color: u32) {
        self.current = color;
        self.hex = format!("#{color:06X}");
        let [r, g, b, _] = rgb(color).to_array();
        let mut hsv = hsv_from_rgb([r, g, b].map(|b| b as f32 / 255.));
        if hsv.1 == 0. {
            hsv.0 = self.hsv.0
        }
        self.hsv = hsv;
    }
    fn remember(&mut self, root: &Path, color: u32) -> Result<()> {
        self.recent.retain(|c| *c != color);
        self.recent.insert(0, color);
        self.recent.truncate(9);
        let data = self
            .recent
            .iter()
            .map(|v| format!("{v:06x}\n"))
            .collect::<String>();
        atomic(&root.join("recent-colors"), data.as_bytes())
    }
}
fn gradient(ui: &mut Ui, r: Rect, colors: [Color32; 4]) {
    let mut mesh = Mesh::default();
    for (p, c) in [
        r.left_top(),
        r.right_top(),
        r.left_bottom(),
        r.right_bottom(),
    ]
    .into_iter()
    .zip(colors)
    {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(mesh);
}
fn picker_target(p: &Painter, point: Pos2) {
    p.circle_stroke(
        point,
        7.,
        Stroke::new(3.5_f32, Color32::from_black_alpha(120)),
    );
    p.circle_stroke(point, 7., Stroke::new(2.0_f32, Color32::WHITE));
}
pub(super) fn spectrum_button(ui: &mut Ui, p: Pos2, current: Option<u32>, s: Style) -> bool {
    let response = tap(
        ui,
        Rect::from_center_size(p, Vec2::splat(30.)),
        "Custom color    HEX / RGB",
    );
    let painter = ui.painter();
    for k in 0..40 {
        let angle = k as f32 * TAU / 40.;
        let at = p + Vec2::angled(angle) * 10.;
        painter.circle_filled(at, 2.35, hsv_color((k as f32 / 40., 0.85, 1.)));
    }
    if response.hovered() || current.is_some() {
        painter.circle_stroke(p, 14., Stroke::new(1_f32, s.fg));
    }
    if let Some(c) = current {
        painter.circle_filled(p, 6.5, rgb(c));
    } else {
        label(ui, p, Align2::CENTER_CENTER, ic::PLUS, 12., s.fg);
    }
    response.clicked()
}
impl Studio {
    pub(super) fn pick_color(&mut self, selected: u32) {
        self.ink.set(selected);
        self.show("Custom color");
    }
    pub(super) fn apply_ink(&mut self, color: u32, exact: bool) {
        self.color = color;
        self.ink.exact = exact;
        if let Some(k) = self.selection
            && let Some(item) = self.items().get(k)
            && (item.color != color || item.exact_color != exact)
            && !matches!(item.kind.as_str(), "Redact" | "Image")
        {
            self.checkpoint();
            let item = &mut self.items_mut()[k];
            item.color = color;
            item.exact_color = exact;
            if item.fill != 0 {
                item.fill = item.tint();
            }
            self.change();
        }
    }
    pub(super) fn color_panel(&mut self, ui: &mut Ui) -> bool {
        let s = style(self.dark);
        let width = ui.available_width();
        let (area, response) = ui.allocate_exact_size(vec2(width, 158.), Sense::click_and_drag());
        let pure = hsv_color((self.ink.hsv.0, 1., 1.));
        gradient(ui, area, [Color32::WHITE, pure, Color32::WHITE, pure]);
        gradient(
            ui,
            area,
            [
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::BLACK,
                Color32::BLACK,
            ],
        );
        let mut changed = false;
        if let Some(p) = response
            .on_hover_cursor(CursorIcon::Crosshair)
            .interact_pointer_pos()
        {
            let p = area.clamp(p);
            self.ink.hsv.1 = (p.x - area.left()) / area.width();
            self.ink.hsv.2 = 1. - (p.y - area.top()) / area.height();
            changed = true;
        }
        picker_target(
            ui.painter(),
            pos2(
                area.left() + area.width() * self.ink.hsv.1,
                area.bottom() - area.height() * self.ink.hsv.2,
            ),
        );
        ui.add_space(3.);
        let (bar, response) = ui.allocate_exact_size(vec2(width, 16.), Sense::click_and_drag());
        for k in 0..6 {
            let x = k as f32 / 6.;
            let a = hsv_color((x, 1., 1.));
            let b = hsv_color(((k + 1) as f32 / 6., 1., 1.));
            gradient(
                ui,
                rect(
                    bar.left() + x * width,
                    bar.top(),
                    width / 6. + 0.2,
                    bar.height(),
                ),
                [a, b, a, b],
            );
        }
        if let Some(p) = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .interact_pointer_pos()
        {
            self.ink.hsv.0 = ((p.x - bar.left()) / width).clamp(0., 1.);
            changed = true;
        }
        picker_target(
            ui.painter(),
            bar.left_center() + vec2(width * self.ink.hsv.0, 0.),
        );
        if changed {
            let [r, g, b, _] = hsv_color(self.ink.hsv).to_array();
            self.ink.current = color_value([r, g, b]);
            self.ink.hex = format!("#{:06X}", self.ink.current);
        }
        ui.add_space(4.);
        ui.horizontal(|u| {
            let (sample, _) = u.allocate_exact_size(vec2(41., 36.), Sense::hover());
            u.painter().rect(
                sample,
                7,
                rgb(self.ink.current),
                Stroke::new(1_f32, s.muted),
                StrokeKind::Inside,
            );
            u.label("HEX");
            let text = u.add(
                egui::TextEdit::singleline(&mut self.ink.hex)
                    .desired_width(88.)
                    .char_limit(10)
                    .font(egui::TextStyle::Monospace),
            );
            if text.changed()
                && let Some(c) = parse_hex(&self.ink.hex)
            {
                let hex = self.ink.hex.clone();
                self.ink.set(c);
                self.ink.hex = hex;
            }
            u.label("RGB");
            let [r, g, b, _] = rgb(self.ink.current).to_array();
            let mut values = [r, g, b];
            let mut edit = false;
            for (channel, help) in values.iter_mut().zip(["Red", "Green", "Blue"]) {
                edit |= u
                    .add_sized([38., 26.], egui::DragValue::new(channel).range(0..=255))
                    .on_hover_text(help)
                    .changed();
            }
            if edit {
                self.ink.set(color_value(values));
            }
        });
        let valid = parse_hex(&self.ink.hex).is_some();
        if !valid {
            ui.colored_label(
                rgb(0xe45262),
                "Enter 3 or 6 hexadecimal digits, such as #11ADE0.",
            );
        }
        ui.label(if self.ink.recent.is_empty() {
            "More colors"
        } else {
            "Recent colors"
        });
        let mut colors = self.ink.recent.clone();
        for c in [
            0, 0xffffff, 0xffd32d, 0x00c2b0, 0x12a3fa, 0xf35abb, 0x9254ff, 0x00ad62, 0xff7733,
        ] {
            if !colors.contains(&c) {
                colors.push(c)
            }
        }
        ui.horizontal(|u| {
            for c in colors.into_iter().take(9) {
                let (r, response) = u.allocate_exact_size(Vec2::splat(32.), Sense::click());
                let response = response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("#{c:06X}"));
                u.painter()
                    .circle(r.center(), 12., rgb(c), Stroke::new(1_f32, s.edge));
                if response.hovered() || c == self.ink.current {
                    u.painter()
                        .circle_stroke(r.center(), 15., Stroke::new(1.5_f32, s.accent));
                }
                if response.clicked() {
                    self.ink.set(c);
                }
            }
        });
        ui.add_space(3.);
        let mut done = false;
        ui.horizontal(|u| {
            if u.add_sized([120., 36.], egui::Button::new("Cancel"))
                .clicked()
            {
                done = true
            }
            let apply = egui::Button::new(egui::RichText::new("Use color").color(Color32::WHITE))
                .fill(s.solid)
                .min_size(vec2(267., 36.));
            if u.add_enabled(valid, apply).clicked()
                || (valid && u.input(|i| i.key_pressed(Key::Enter)))
            {
                let color = self.ink.current;
                self.apply_ink(color, true);
                if let Err(e) = self.ink.remember(&self.root, color) {
                    self.notify(format!("Could not save recent colors. {e}"))
                }
                done = true;
            }
        });
        done
    }
}

// Coordinates are screen points independent of canvas zoom. All vertices
// are relative to the writing tip, including the flat tip of the marker.
pub(super) fn pen(painter: &Painter, tip: Pos2, ink: Color32, marker: bool) {
    let axis = vec2(0.68, -0.733).normalized();
    let side = axis.rot90();
    let p = |along: f32, across: f32| tip + axis * along + side * across;
    let w = if marker { 5. } else { 3.5 };
    let outline = if marker {
        vec![
            tip,
            p(1., -3.),
            p(7., -w),
            p(24., -w),
            p(26., -3.),
            p(26., 3.),
            p(24., w),
            p(7., w),
            p(2., 3.),
        ]
    } else {
        vec![
            tip,
            p(8., -w),
            p(24., -w),
            p(26., -2.),
            p(26., 2.),
            p(24., w),
            p(8., w),
        ]
    };
    let dark = rgb(0x182339);
    painter.add(Shape::closed_line(
        outline.clone(),
        Stroke::new(3.6_f32, Color32::WHITE),
    ));
    painter.add(Shape::convex_polygon(
        outline,
        ink,
        Stroke::new(1.35_f32, dark),
    ));
    if !marker {
        painter.add(Shape::convex_polygon(
            vec![p(2., 0.), p(8., -2.9), p(8., 2.9)],
            rgb(0xffe1b9),
            Stroke::NONE,
        ));
    }
    painter.line_segment([p(8., -w), p(8., w)], Stroke::new(1.4_f32, dark));
    painter.line_segment([p(20., -w), p(20., w)], Stroke::new(2.1_f32, dark));
    painter.line_segment(
        [p(10., -1.6), p(18., -1.6)],
        Stroke::new(1.3_f32, Color32::from_white_alpha(195)),
    );
    painter.circle_filled(tip, 1.1, ink);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_hex_input_and_recent_history() -> Result<()> {
        assert_eq!(parse_hex("#09F"), Some(0x0099ff));
        assert_eq!(parse_hex("0eca72"), Some(0x0eca72));
        assert_eq!(parse_hex("GG1234"), None);
        let tmp = tempfile::tempdir()?;
        let mut colors = Ink::new(tmp.path());
        for c in [0x0099ff, 0, 0xffffff, 0, 0xf0312b] {
            colors.remember(tmp.path(), c)?;
        }
        assert_eq!(
            Ink::new(tmp.path()).recent,
            [0xf0312b, 0, 0xffffff, 0x0099ff]
        );
        Ok(())
    }
}
