//! Connector targets use the same routed segments and node IDs as the renderer.
use super::drawing::Item;
use egui::{Pos2, Rect, pos2};

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Join {
    Start,
    End,
    Split,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Target {
    pub line: usize,
    pub point: Pos2,
    pub join: Join,
}

fn nearest(p: Pos2, a: Pos2, b: Pos2) -> Pos2 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.)
}

pub(super) fn target(items: &[Item], id: u64, rect: Rect, zoom: f32) -> Option<Target> {
    let p = rect.center();
    let tolerance = (rect.width().min(rect.height()) * 0.4).clamp(10. / zoom, 34. / zoom);
    let mut best = None;
    let mut distance = tolerance;
    for (index, line) in items.iter().enumerate().rev() {
        if !line.line() || (id != 0 && (line.from == id || line.to == id)) {
            continue;
        }
        let (a, b) = line.endpoints(items);
        if a.distance(b) * zoom < 6. {
            continue;
        }
        let point = if line.kind == "Elbow" {
            let bend = pos2(b.x, a.y);
            let x = nearest(p, a, bend);
            let y = nearest(p, bend, b);
            if p.distance(x) < p.distance(y) { x } else { y }
        } else {
            nearest(p, a, b)
        };
        let d = point.distance(p);
        if d >= distance {
            continue;
        }
        let join = if line.from == 0 && p.distance(a) * zoom < 14. {
            Join::Start
        } else if line.to == 0 && p.distance(b) * zoom < 14. {
            Join::End
        } else if point.distance(a).min(point.distance(b)) * zoom > 8. {
            Join::Split
        } else {
            continue;
        };
        distance = d;
        best = Some(Target {
            line: index,
            point,
            join,
        });
    }
    best
}

impl Target {
    pub(super) fn connect(
        self,
        items: &mut Vec<Item>,
        node: usize,
        fit: bool,
        zoom: f32,
        next_id: u64,
    ) {
        let id = items[node].id;
        let line = self.line;
        match self.join {
            Join::Start => items[line].from = id,
            Join::End => items[line].to = id,
            Join::Split => {
                // A default-size symbol can be wider than the gap between two nodes.
                // Preserve explicit sizing and the size of already existing symbols.
                if fit {
                    let (a, b) = items[line].endpoints(items);
                    let size = items[node].rect().size();
                    let room = |end: Pos2| {
                        let d = (end - self.point).abs();
                        ((d.x - 12. / zoom) / size.x).max((d.y - 12. / zoom) / size.y) * 2.
                    };
                    let scale = room(a).min(room(b)).clamp(0.18, 1.);
                    let r = Rect::from_center_size(self.point, size * scale);
                    items[node].a = r.min;
                    items[node].b = r.max;
                }
                let mut second = items[line].clone();
                second.id = next_id;
                second.from = id;
                second.a = self.point;
                second.label.clear();
                items[line].to = id;
                items[line].b = self.point;
                items.push(second);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn item(id: u64, kind: &str, x: f32, y: f32) -> Item {
        let c = pos2(x, y);
        Item::new(id, kind, c - vec2(24., 20.), c + vec2(24., 20.), 0xeba328)
    }

    #[test]
    fn insert_keeps_bindings_style_and_one_label_after_reopen() {
        for kind in super::super::drawing::CONNECTORS {
            let mut line = item(4, kind, 0., 0.);
            line.from = 2;
            line.to = 3;
            line.width = 4.5;
            line.label = "GET".into();
            line.exact_color = true;
            let mut scene = vec![
                item(2, "Browser", 0., 0.),
                item(3, "Server", 360., 0.),
                line,
                item(5, "Cache", 175., 1.),
            ];
            target(&scene, 5, scene[3].rect(), 1.)
                .unwrap()
                .connect(&mut scene, 3, true, 1., 6);
            let mut scene: Vec<Item> =
                serde_json::from_slice(&serde_json::to_vec(&scene).unwrap()).unwrap();
            assert_eq!(
                (scene[2].from, scene[2].to, scene[4].from, scene[4].to),
                (2, 5, 5, 3)
            );
            assert_eq!(scene[2].label, "GET");
            assert_eq!(scene[4].label, "");
            assert_eq!(scene[4].kind, *kind);
            assert_eq!(scene[4].id, 6);
            assert_eq!(scene[4].width, 4.5);
            assert!(scene[4].exact_color);
            assert!(target(&scene, 5, scene[3].rect(), 1.).is_none());
            let before = (scene[2].endpoints(&scene), scene[4].endpoints(&scene));
            scene[3].translate(vec2(0., 140.));
            assert_ne!(before.0, scene[2].endpoints(&scene));
            assert_ne!(before.1, scene[4].endpoints(&scene));
        }
    }

    #[test]
    fn loose_ends_elbows_and_nearest_line() {
        let mut scene = vec![
            Item::new(1, "Elbow", Pos2::ZERO, pos2(300., 240.), 0),
            Item::new(2, "Arrow", pos2(0., 10.), pos2(300., 10.), 0),
            item(3, "Queue", 300., 240.),
        ];
        let pick = |x, y| target(&scene, 3, item(3, "Queue", x, y).rect(), 1.);
        assert!(pick(150., 120.).is_none());
        assert_eq!(pick(300., 120.).unwrap().join, Join::Split);
        assert_eq!(pick(120., 9.).unwrap().line, 1);
        assert_eq!(pick(1., 0.).unwrap().join, Join::Start);
        let end = pick(300., 240.).unwrap();
        assert_eq!(end.join, Join::End);
        end.connect(&mut scene, 2, false, 1., 4);
        assert_eq!(scene[0].to, 3);
        assert_eq!(scene.len(), 3);
    }
}
