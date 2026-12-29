//! Persist manual geometry as fractions of the terminal area. Automatic
//! cards keep their old cascade until moved. Never change a PTY on focus.
use super::{Axis, Id, Tab};
use lumen_core::layout::{Float, Rect};
use rune::{Drag, Phase};

pub(super) type Size = (f32, f32);

fn cascade(w: f32, h: f32, count: usize) -> Vec<Rect> {
    let (pw, ph) = ((w * 0.78).round(), (h * 0.76).round());
    let depth = count
        .saturating_sub(1)
        .min(4)
        .min(((h - ph - 12.) / 27.) as usize);
    let dx = ((w - pw - 12.) / depth.max(1) as f32)
        .floor()
        .clamp(0., 28.);
    let dy = ((h - ph - 12.) / depth.max(1) as f32)
        .floor()
        .clamp(0., 32.);
    let x = ((w - pw - dx * depth as f32) * 0.5).round();
    let y = ((h - ph - dy * depth as f32) * 0.5).round();
    (0..count.min(depth + 1))
        .map(|n| Rect {
            x: x + n as f32 * dx,
            y: y + n as f32 * dy,
            w: pw,
            h: ph,
        })
        .collect()
}

fn extent(size: f32, requested: f32, min: f32) -> f32 {
    requested.clamp((size * 0.2).max(min).min(size), size)
}

fn project(r: Rect, (w, h): Size) -> Rect {
    let width = extent(w, (r.w * w).round(), 264.);
    let height = extent(h, (r.h * h).round(), 148.);
    Rect {
        x: (r.x * w).round().clamp(0., w - width),
        y: (r.y * h).round().clamp(0., h - height),
        w: width,
        h: height,
    }
}

pub(super) fn cards(tab: &Tab, (w, h): Size) -> Vec<(Id, Rect)> {
    let floats = &tab.ws.floats;
    let auto = cascade(w, h, floats.iter().filter(|f| !f.positioned).count());
    let mut remaining = auto.iter().rev();
    let mut visible = Vec::new();
    for f in floats.iter().rev() {
        let r = if f.positioned {
            project(f.rect, (w, h))
        } else if let Some(r) = remaining.next() {
            *r
        } else {
            continue;
        };
        visible.push((f.id, r));
    }
    visible.reverse();
    visible
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handle {
    Title,
    Edge(i8, i8),
}

fn adjust(r: Rect, handle: Handle, (dx, dy): Size, (w, h): Size) -> Rect {
    if !dx.is_finite() || !dy.is_finite() {
        return r;
    }
    let mut next = r;
    match handle {
        Handle::Title => {
            next.x = (r.x + dx).clamp(0., (w - r.w).max(0.));
            next.y = (r.y + dy).clamp(0., (h - r.h).max(0.));
        }
        Handle::Edge(x, y) => {
            if x < 0 {
                next.w = extent(w, r.w - dx, 264.).min(r.x + r.w);
                next.x = (r.x + r.w - next.w).max(0.);
            } else if x > 0 {
                next.w = extent(w, r.w + dx, 264.).min(w - r.x);
            }
            if y < 0 {
                next.h = extent(h, r.h - dy, 148.).min(r.y + r.h);
                next.y = (r.y + r.h - next.h).max(0.);
            } else if y > 0 {
                next.h = extent(h, r.h + dy, 148.).min(h - r.y);
            }
        }
    }
    next
}

fn store(f: &mut Float, r: Rect, (w, h): Size) {
    let width = (r.w / w).clamp(0.2, 1.);
    let height = (r.h / h).clamp(0.2, 1.);
    f.rect = Rect {
        x: (r.x / w).clamp(0., 1. - width),
        y: (r.y / h).clamp(0., 1. - height),
        w: width,
        h: height,
    };
    f.positioned = true;
}

impl Tab {
    pub(super) fn restack(&mut self) {
        self.zoom = false;
        for f in &mut self.ws.floats {
            f.positioned = false;
        }
    }

    /// Use displacement since pointer down, even after redraw/reordering.
    pub(super) fn drag_float(
        &mut self,
        id: Id,
        handle: Handle,
        start: Rect,
        size: Size,
        drag: &mut Drag,
    ) {
        if self.zoom || !self.ws.focused_float() || size.0 < 1. || size.1 < 1. {
            return;
        }
        if drag.phase == Phase::Down {
            self.focus(id);
        }
        let Some(f) = self.ws.floats.last_mut().filter(|f| f.id == id) else {
            return;
        };
        if drag.phase == Phase::Down {
            // Keep the exact normalized rectangle through a cancelled drag,
            // including when the small-window minimum is currently clamping it.
            let saved = if f.positioned { f.rect } else { start };
            drag.data_rect = [saved.x, saved.y, saved.w, saved.h];
            drag.data_xy = size.into();
            drag.data = if f.positioned { 1. } else { 0. };
            return;
        }
        let [x, y, w, h] = drag.data_rect;
        let origin = Rect { x, y, w, h };
        let size = (drag.data_xy[0], drag.data_xy[1]);
        if size.0 <= 0. || size.1 <= 0. {
            return;
        }
        if drag.cancelled() || drag.dx.abs().max(drag.dy.abs()) < 2. {
            if drag.data == 0. {
                f.positioned = false;
            } else {
                f.rect = origin;
            }
            return;
        }
        let origin = if drag.data == 0. {
            origin
        } else {
            project(origin, size)
        };
        store(f, adjust(origin, handle, (drag.dx, drag.dy), size), size);
    }

    pub(super) fn move_pane(&mut self, dir: &str, size: Size) {
        let Some(id) = self.ws.focus else { return };
        self.zoom = false;
        if self.ws.focused_float() {
            let delta = match dir {
                "h" => (-24., 0.),
                "l" => (24., 0.),
                "k" => (0., -24.),
                "j" => (0., 24.),
                _ => return,
            };
            self.adjust_front(size, Handle::Title, delta);
        } else if let Some(other) = self.ws.neighbor(id, dir)
            && let Some(tree) = self.ws.tree.as_mut()
        {
            tree.swap(id, other);
        }
    }

    pub(super) fn swap_next(&mut self, back: bool, size: Size) {
        let Some(id) = self.ws.focus else { return };
        if self.ws.focused_float() {
            if self.ws.floats.len() < 2 || size.0 < 1. || size.1 < 1. {
                return;
            }
            // A slot includes size as well as position. Resolve automatic slots
            // once, then rotate the other IDs so Tab and Shift+Tab are inverses.
            let slots = cards(self, size);
            for f in &mut self.ws.floats {
                if !f.positioned
                    && let Some((_, rect)) = slots.iter().find(|(key, _)| *key == f.id)
                {
                    store(f, *rect, size);
                }
            }
            let (front, rest) = self.ws.floats.split_last_mut().unwrap();
            if back {
                rest.rotate_right(1);
            }
            let other = &mut rest[0];
            other.positioned = true;
            std::mem::swap(&mut front.rect, &mut other.rect);
            if !back {
                rest.rotate_left(1);
            }
        } else if let Some(tree) = self.ws.tree.as_mut() {
            let leaves = tree.leaves();
            if let Some(i) = leaves.iter().position(|&n| n == id) {
                let step = if back { leaves.len() - 1 } else { 1 };
                tree.swap(id, leaves[(i + step) % leaves.len()]);
            }
        }
        self.zoom = false;
    }

    pub(super) fn resize_pane(&mut self, dir: &str, size: Size) {
        let Some(id) = self.ws.focus else { return };
        self.zoom = false;
        if self.ws.focused_float() {
            let (handle, delta) = match dir {
                "h" => (Handle::Edge(1, 0), (-24., 0.)),
                "l" => (Handle::Edge(1, 0), (24., 0.)),
                "k" => (Handle::Edge(0, 1), (0., -24.)),
                "j" => (Handle::Edge(0, 1), (0., 24.)),
                "+" => (Handle::Edge(1, 1), (24., 24.)),
                "-" => (Handle::Edge(1, 1), (-24., -24.)),
                _ => return,
            };
            self.adjust_front(size, handle, delta);
        } else if let Some(tree) = self.ws.tree.as_mut() {
            let delta = if matches!(dir, "h" | "k" | "-") {
                -0.05
            } else {
                0.05
            };
            match dir {
                "h" | "l" => tree.shift_edge(id, Axis::Vertical, delta),
                "k" | "j" => tree.shift_edge(id, Axis::Horizontal, delta),
                "+" | "-" => tree.resize(id, delta),
                _ => false,
            };
        }
    }

    fn adjust_front(&mut self, size: Size, handle: Handle, delta: Size) {
        if size.0 < 1. || size.1 < 1. {
            return;
        }
        if let Some((_, start)) = cards(self, size).last()
            && let Some(f) = self.ws.floats.last_mut()
        {
            store(f, adjust(*start, handle, delta, size), size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_keeps_term_size_and_exposes_each_clickable_title() {
        for (w, h) in [(480., 256.), (720., 338.), (1440., 856.), (2560., 1376.)] {
            let first = cascade(w, h, 1)[0];
            for n in 1..=32 {
                let stack = cascade(w, h, n);
                assert!(!stack.is_empty() && stack.len() <= 5);
                for r in &stack {
                    assert_eq!((r.w, r.h), (first.w, first.h));
                    assert!(r.x >= 0. && r.y >= 0. && r.x + r.w <= w && r.y + r.h <= h);
                }
                assert!(
                    stack
                        .windows(2)
                        .all(|p| p[0].x < p[1].x && p[0].y + 27. <= p[1].y)
                );
            }
        }
    }

    use lumen_core::layout::{Snapshot, Workspace};

    #[test]
    fn manual_float_positions_survive_focus_cycle_resize_and_legacy_layouts() {
        let mut t = Tab::from(Workspace::new("shell".into(), 1));
        let size = (1440., 856.);
        for id in 2..=12 {
            t.ws.add_float(id);
            t.focus(id);
        }
        let (_, first) = *cards(&t, size).last().unwrap();
        t.move_pane("h", size);
        t.resize_pane("k", size);
        let (_, manual) = *cards(&t, size).last().unwrap();
        assert_eq!(
            manual,
            Rect {
                x: first.x - 24.,
                h: first.h - 24.,
                ..first
            }
        );
        for _ in 0..11 {
            t.cycle(false);
            assert!(cards(&t, size).contains(&(12, manual)));
            assert_eq!(cards(&t, size).last().unwrap().0, t.ws.focus.unwrap());
        }
        t.switch_layer();
        let snapshot = Snapshot {
            version: 1,
            active: 0,
            workspaces: vec![t.ws.clone()],
        };
        let mut data = serde_json::to_value(snapshot).unwrap();
        let load = |v: &serde_json::Value| {
            Tab::from(
                Snapshot::decode(&serde_json::to_vec(v).unwrap())
                    .unwrap()
                    .workspaces
                    .remove(0),
            )
        };
        let mut restored = load(&data);
        assert!(!restored.ws.show_floats);
        restored.switch_layer();
        assert!(cards(&restored, size).contains(&(12, manual)));
        let small = cards(&restored, (480., 256.)).pop().unwrap().1;
        assert!(small.x + small.w <= 480. && small.h + small.y <= 256.);
        restored.restack();
        for item in data["workspaces"][0]["floats"].as_array_mut().unwrap() {
            item.as_object_mut().unwrap().remove("positioned");
        }
        assert_eq!(cards(&load(&data), size), cards(&restored, size));
    }

    #[test]
    fn gesture_edges_keep_opposite_anchor_and_pass_snapshot_validation() {
        for size @ (w, h) in [(480., 256.), (760., 512.), (1333., 789.), (3840., 2160.)] {
            let r = cascade(w, h, 1)[0];
            for x in -1..=1 {
                for y in -1..=1 {
                    let handle = if x == 0 && y == 0 {
                        Handle::Title
                    } else {
                        Handle::Edge(x, y)
                    };
                    for dx in [-1e8, -100., 0., 36., 1e8, f32::NAN] {
                        for dy in [-1e8, -100., 0., 40., 1e8, f32::INFINITY] {
                            let a = adjust(r, handle, (dx, dy), size);
                            assert!(a.x >= 0. && a.y >= 0. && a.w >= 264. && a.h >= 148.);
                            assert!(a.x + a.w <= w + 0.01 && a.y + a.h <= h + 0.01);
                            if handle == Handle::Title {
                                assert_eq!((a.w, a.h), (r.w, r.h));
                            } else {
                                assert!(if x < 0 {
                                    (a.x + a.w - r.x - r.w).abs() < 0.01
                                } else {
                                    a.x == r.x
                                });
                                assert!(if y < 0 {
                                    (a.y + a.h - r.y - r.h).abs() < 0.01
                                } else {
                                    a.y == r.y
                                });
                                if x == 0 {
                                    assert_eq!(a.w, r.w);
                                }
                                if y == 0 {
                                    assert_eq!(a.h, r.h);
                                }
                            }
                            let mut ws = Workspace::new("shell".into(), 1);
                            ws.add_float(2);
                            store(&mut ws.floats[0], a, size);
                            let snap = Snapshot {
                                version: 1,
                                active: 0,
                                workspaces: vec![ws],
                            };
                            assert!(
                                Snapshot::decode(&serde_json::to_vec_pretty(&snap).unwrap())
                                    .is_ok()
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn directional_swaps_preserve_identity_focus_and_nested_split_ratios() {
        for n in 2..=32 {
            let mut t = Tab::from(Workspace::new("test".into(), 1));
            for id in 2..=n {
                t.ws.insert(
                    id,
                    if id % 2 == 0 {
                        Axis::Vertical
                    } else {
                        Axis::Horizontal
                    },
                );
            }
            t.focus(n);
            let mut before = t.ws.ids();
            for d in ["h", "k", "l", "j", "k", "h"] {
                let expected = t.ws.neighbor(n, d);
                let mut leaves = t.ws.ids();
                if let Some(id) = expected {
                    let a = leaves.iter().position(|&a| a == id).unwrap();
                    let b = leaves.iter().position(|&a| a == n).unwrap();
                    leaves.swap(a, b);
                }
                t.move_pane(d, (1440., 860.));
                assert_eq!(t.ws.ids(), leaves);
                assert_eq!(t.ws.focus, Some(n));
            }
            let saved = serde_json::to_vec(&t.ws).unwrap();
            t.swap_next(false, (1200., 800.));
            t.swap_next(true, (1200., 800.));
            assert_eq!(serde_json::to_vec(&t.ws).unwrap(), saved);
            for d in ["h", "j", "k", "l", "+", "-"] {
                for _ in 0..32 {
                    t.resize_pane(d, (1200., 800.));
                }
            }
            before.sort();
            let mut after = t.ws.ids();
            after.sort();
            assert_eq!(before, after);
            assert_eq!(t.ws.focus, Some(n));
            let snap = Snapshot {
                version: 1,
                workspaces: vec![t.ws],
                active: 0,
            };
            assert!(Snapshot::decode(&serde_json::to_vec(&snap).unwrap()).is_ok());
        }
    }

    #[test]
    fn floating_swap_moves_the_slot_not_focus_and_reverses() {
        let size = (1440., 860.);
        for n in 2..=31 {
            let mut t = Tab::from(Workspace::new("test".into(), 1));
            for id in 2..=n + 1 {
                t.ws.add_float(id);
                t.focus(id);
                t.resize_pane("-", size);
                t.move_pane(if id % 2 == 0 { "h" } else { "l" }, size);
            }
            let before = serde_json::to_value(&t.ws).unwrap();
            let first = t.ws.floats[0].rect;
            t.swap_next(false, size);
            assert_eq!(t.ws.focus, Some(n + 1));
            assert_eq!(t.ws.floats.last().unwrap().rect, first);
            t.swap_next(true, size);
            assert_eq!(before, serde_json::to_value(&t.ws).unwrap());
        }
    }
}
