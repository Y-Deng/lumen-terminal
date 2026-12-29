//! Finite model checks of session state. Each path starts in a single fresh
//! workspace; test every transition through depth six, not a sample of examples.
use super::*;
use std::collections::BTreeSet;

#[test]
fn all_small_workspace_traces_preserve_identity_and_visible_focus() {
    fn visit(t: &Tab, depth: u64) -> usize {
        let ids = t.ws.ids();
        let unique: BTreeSet<_> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len());
        let active = t.ws.focus.unwrap();
        assert!(unique.contains(&active));
        let tree = t.ws.tree.as_ref().unwrap();
        assert!(tree.contains(t.tile));
        assert!(tree.contains(active) ^ t.ws.focused_float());
        if t.ws.focused_float() {
            assert_eq!(t.ws.floats.last().map(|p| p.id), Some(active));
        }
        assert_eq!(t.ws.focused_float(), t.ws.show_floats);
        assert_eq!(t.float.is_some(), !t.ws.floats.is_empty());
        let mut cycling = Tab::from(t.ws.clone());
        let mut seen = BTreeSet::new();
        let n = if t.ws.focused_float() {
            t.ws.floats.len()
        } else {
            tree.leaves().len()
        };
        for _ in 0..n {
            assert!(seen.insert(cycling.ws.focus.unwrap()));
            cycling.cycle(false);
        }
        assert_eq!(cycling.ws.focus, Some(active));
        if depth == 6 {
            return 1;
        }
        let mut count = 1;
        for action in 0..8 {
            let mut next = Tab {
                ws: t.ws.clone(),
                tile: t.tile,
                float: t.float,
                zoom: t.zoom,
            };
            let new = depth + 2;
            let mut expected = unique.clone();
            match action {
                0 | 1 => {
                    next.ws.insert(
                        new,
                        if action == 0 {
                            Axis::Vertical
                        } else {
                            Axis::Horizontal
                        },
                    );
                    next.focus(new);
                    expected.insert(new);
                    assert_eq!(t.ws.focused_float(), next.ws.focused_float());
                }
                2 if t.ws.floats.is_empty() => {
                    next.ws.add_float(new);
                    next.focus(new);
                    expected.insert(new);
                }
                2 => next.switch_layer(),
                3 => next.cycle(false),
                4 => next.cycle(true),
                5 | 6 if ids.len() > 1 => {
                    let id = if action == 5 { active } else { ids[0] };
                    next.remove(id);
                    expected.remove(&id);
                }
                7 if t.ws.focused_float() || tree.leaves().len() > 1 => {
                    next.ws.toggle_float(active);
                    next.repair();
                    assert_eq!(next.ws.focus, Some(active));
                }
                _ => continue,
            }
            assert_eq!(expected, next.ws.ids().into_iter().collect::<BTreeSet<_>>());
            count += visit(&next, depth + 1);
        }
        count
    }
    let count = visit(&Tab::from(Workspace::new("test".into(), 1)), 0);
    println!("checked {count} workspace states including repeated paths");
    assert!(count > 100000);
}

#[test]
fn navigation_follows_visible_order_even_after_click_and_restore() {
    for n in 2..=31 {
        let mut t = Tab::from(Workspace::new("test".into(), 1));
        for id in 2..=n + 1 {
            t.ws.add_float(id);
            t.focus(id);
        }
        t.focus(2);
        let mut t = Tab::from(t.ws.clone());
        let order: Vec<_> = t.ws.floats.iter().map(|f| f.id).collect();
        for id in order.iter().rev().skip(1).chain(order.last()) {
            t.cycle(true);
            assert_eq!(t.ws.focus, Some(*id));
            assert_eq!(t.ws.floats.last().unwrap().id, *id);
        }
        for id in &order {
            t.cycle(false);
            assert_eq!(t.ws.focus, Some(*id));
        }
        assert_eq!(t.tile, 1);
    }
}

#[test]
fn hidden_floats_survive_last_tile_exiting() {
    for n in 1..32 {
        let mut t = Tab::from(Workspace::new("test".into(), 1));
        for id in 2..=n + 1 {
            t.ws.add_float(id);
            t.focus(id);
        }
        t.switch_layer();
        t.remove(1);
        assert_eq!(t.ws.ids().len(), n as usize);
        assert!(t.ws.tree.as_ref().unwrap().contains(t.ws.focus.unwrap()));
    }
}

#[test]
fn settings_are_bounded_and_idempotent() {
    for value in [-100., 0., 0.85, 1., 2.49, 1e30, f32::NAN, f32::INFINITY] {
        for i in 0..=u8::MAX {
            let mut d = preferences::Display {
                scale: value,
                lines: i,
                accent: i as usize,
                ..Default::default()
            };
            d.normalize();
            let normalized = d.clone();
            d.normalize();
            assert_eq!(d, normalized);
            assert!((0.7..=2.5).contains(&d.scale));
            assert!((1..=12).contains(&d.lines));
            assert!(d.accent < preferences::COLORS.len());
            assert_eq!(
                serde_json::from_slice::<preferences::Display>(&serde_json::to_vec(&d).unwrap())
                    .unwrap(),
                d
            );
            d.zoom(0);
            assert_eq!(d.scale, 1.);
        }
    }
}

#[test]
fn active_tab_always_accessible() {
    for w in (480..=3300).step_by(17) {
        for n in 1..=32 {
            for active in 0..n {
                let r = ui::tab_range(w as f32, n, active);
                assert!(r.contains(&active) && r.end <= n);
            }
        }
    }
}

#[test]
fn tiling_uses_shared_edges_not_creation_order_or_diagonal_centres() {
    for ids in [[1, 2, 3], [99, 1, 44], [1, 9, 2]] {
        let [left, top, bottom] = ids;
        let mut t = Tab::from(Workspace::new("test".into(), left));
        t.ws.insert(top, Axis::Vertical);
        t.ws.insert(bottom, Axis::Horizontal);
        t.focus(bottom);
        for (dir, expected) in [
            ("l", bottom),
            ("j", bottom),
            ("h", left),
            ("k", left),
            ("j", left),
            ("l", top),
            ("k", top),
            ("l", top),
            ("j", bottom),
            ("k", top),
            ("h", left),
        ] {
            t.navigate(dir);
            assert_eq!(t.ws.focus, Some(expected), "dir {dir}, {ids:?}");
        }
    }
}
