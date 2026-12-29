use serde::{Deserialize, Serialize};
pub type Id = u64;
pub const MAX_PANES: usize = 32;
pub const MAX_WORKSPACES: usize = 16;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
/// A boundary between consecutive leaves in layout order. The pair remains
/// stable while either side resizes, even for identical nested split axes.
#[derive(Clone, Copy, Debug)]
pub struct Divider {
    pub before: Id,
    pub after: Id,
    pub axis: Axis,
    pub parent: Rect,
    pub ratio: f32,
}
impl Divider {
    pub fn extent(self) -> f32 {
        match self.axis {
            Axis::Vertical => self.parent.w,
            Axis::Horizontal => self.parent.h,
        }
    }

    pub fn hit_rect(self, width: f32) -> Rect {
        let offset = self.extent() * self.ratio - width / 2.;
        let r = self.parent;
        match self.axis {
            Axis::Vertical => Rect {
                x: r.x + offset,
                w: width,
                ..r
            },
            Axis::Horizontal => Rect {
                y: r.y + offset,
                h: width,
                ..r
            },
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Tree {
    Leaf(Id),
    Split {
        axis: Axis,
        ratio: f32,
        a: Box<Tree>,
        b: Box<Tree>,
    },
}
impl Tree {
    fn remap(&mut self, ids: &std::collections::BTreeMap<Id, Id>) {
        match self {
            Self::Leaf(id) => *id = ids[id],
            Self::Split { a, b, .. } => {
                a.remap(ids);
                b.remap(ids);
            }
        }
    }
    fn valid(&self, depth: usize) -> bool {
        depth < MAX_PANES
            && match self {
                Self::Leaf(id) => *id > 0,
                Self::Split { ratio, a, b, .. } => {
                    ratio.is_finite()
                        && (0.15..=0.85).contains(ratio)
                        && a.valid(depth + 1)
                        && b.valid(depth + 1)
                }
            }
    }
    pub fn swap(&mut self, first: Id, second: Id) {
        match self {
            Self::Leaf(id) => {
                if *id == first {
                    *id = second;
                } else if *id == second {
                    *id = first;
                }
            }
            Self::Split { a, b, .. } => {
                a.swap(first, second);
                b.swap(first, second);
            }
        }
    }
    pub fn contains(&self, target: Id) -> bool {
        match self {
            Self::Leaf(id) => *id == target,
            Self::Split { a, b, .. } => a.contains(target) || b.contains(target),
        }
    }
    pub fn leaves(&self) -> Vec<Id> {
        match self {
            Self::Leaf(id) => vec![*id],
            Self::Split { a, b, .. } => [a.leaves(), b.leaves()].concat(),
        }
    }
    pub fn split(&mut self, target: Id, new: Id, axis: Axis) -> bool {
        match self {
            Self::Leaf(id) if *id == target => {
                *self = Self::Split {
                    axis,
                    ratio: 0.5,
                    a: Box::new(Self::Leaf(target)),
                    b: Box::new(Self::Leaf(new)),
                };
                true
            }
            Self::Split { a, b, .. } => a.split(target, new, axis) || b.split(target, new, axis),
            _ => false,
        }
    }
    pub fn remove(self, id: Id) -> Option<Self> {
        match self {
            Self::Leaf(i) => (i != id).then_some(Self::Leaf(i)),
            Self::Split { axis, ratio, a, b } => match (a.remove(id), b.remove(id)) {
                (Some(a), Some(b)) => Some(Self::Split {
                    axis,
                    ratio,
                    a: Box::new(a),
                    b: Box::new(b),
                }),
                (Some(t), None) | (None, Some(t)) => Some(t),
                _ => None,
            },
        }
    }
    pub fn rects(&self, r: Rect, out: &mut Vec<(Id, Rect)>) {
        self.layout(r, out, &mut |_| {});
    }

    pub fn layout(&self, r: Rect, out: &mut Vec<(Id, Rect)>, divider: &mut impl FnMut(Divider)) {
        match self {
            Self::Leaf(id) => out.push((*id, r)),
            Self::Split { axis, ratio, a, b } => {
                let k = ratio.clamp(0.15, 0.85);
                let extent = match axis {
                    Axis::Vertical => r.w,
                    Axis::Horizontal => r.h,
                };
                let first = extent * k;
                let second = extent - first;
                // A narrow split still gives both children room. Each keeps at
                // least half its share when the normal four-pixel gap cannot fit.
                let gap = (first.min(second) / 2.).min(2.);
                let (ra, rb) = match axis {
                    Axis::Vertical => (
                        Rect {
                            w: first - gap,
                            ..r
                        },
                        Rect {
                            x: r.x + first + gap,
                            w: second - gap,
                            ..r
                        },
                    ),
                    Axis::Horizontal => (
                        Rect {
                            h: first - gap,
                            ..r
                        },
                        Rect {
                            y: r.y + first + gap,
                            h: second - gap,
                            ..r
                        },
                    ),
                };
                a.layout(ra, out, divider);
                let mid = out.len();
                b.layout(rb, out, divider);
                divider(Divider {
                    before: out[mid - 1].0,
                    after: out[mid].0,
                    axis: *axis,
                    parent: r,
                    ratio: k,
                });
            }
        }
    }
    /// Use total displacement from pointer-down. Repeated moves at a clamped
    /// edge, direction reversals and a cancelled drag must not accumulate drift.
    pub fn drag_divider(&mut self, divider: Divider, delta: f32) -> bool {
        let Self::Split { axis, ratio, a, b } = self else {
            return false;
        };
        if !delta.is_finite()
            || !divider.ratio.is_finite()
            || !divider.extent().is_finite()
            || divider.extent() <= 0.
        {
            return false;
        }
        if a.contains(divider.before) && b.contains(divider.after) {
            if *axis != divider.axis {
                return false;
            }
            let next = (divider.ratio + delta / divider.extent()).clamp(0.15, 0.85);
            let changed = *ratio != next;
            *ratio = next;
            return changed;
        }
        a.drag_divider(divider, delta) || b.drag_divider(divider, delta)
    }
    /// Move the nearest divider on the requested axis. Prefer the requested
    /// edge of the leaf; at the outside of the workspace move the opposite
    /// edge in the same direction. Never resize an unrelated split.
    pub fn shift_edge(&mut self, id: Id, axis: Axis, delta: f32) -> bool {
        fn shift(t: &mut Tree, id: Id, axis: Axis, delta: f32, prefer: bool) -> bool {
            let Tree::Split {
                axis: split,
                ratio,
                a,
                b,
            } = t
            else {
                return false;
            };
            let first = a.contains(id);
            let child = if first { a } else { b };
            if shift(child, id, axis, delta, prefer) {
                return true;
            }
            if *split == axis && first == prefer {
                *ratio = (*ratio + delta).clamp(0.15, 0.85);
                return true;
            }
            false
        }
        self.contains(id)
            && delta.is_finite()
            && delta != 0.
            && (shift(self, id, axis, delta, delta > 0.)
                || shift(self, id, axis, delta, delta < 0.))
    }
    pub fn resize(&mut self, id: Id, delta: f32) -> bool {
        match self {
            Self::Leaf(_) => false,
            Self::Split { ratio, a, b, .. } => {
                if a.resize(id, delta) || b.resize(id, delta) {
                    return true;
                }
                if a.leaves().contains(&id) {
                    *ratio = (*ratio + delta).clamp(0.15, 0.85);
                    true
                } else if b.leaves().contains(&id) {
                    *ratio = (*ratio - delta).clamp(0.15, 0.85);
                    true
                } else {
                    false
                }
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Float {
    pub id: Id,
    pub rect: Rect,
    /// False for legacy layouts and new floats that still follow the automatic cascade.
    #[serde(default)]
    pub positioned: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub tree: Option<Tree>,
    pub floats: Vec<Float>,
    pub show_floats: bool,
    pub focus: Option<Id>,
}
impl Workspace {
    pub fn focused_float(&self) -> bool {
        self.show_floats && self.floats.iter().any(|f| Some(f.id) == self.focus)
    }
    pub fn add_float(&mut self, id: Id) {
        // Cascade without moving existing panes; focus order is independent
        // of this paint/z order so cycling cannot get stuck on two panes.
        let offset = (self.floats.len() % 5) as f32 * 0.035;
        self.floats.push(Float {
            id,
            positioned: false,
            rect: Rect {
                x: 0.08 + offset,
                y: 0.08 + offset,
                w: 0.7,
                h: 0.7,
            },
        });
        self.show_floats = true;
        self.focus = Some(id);
    }
    pub fn insert(&mut self, id: Id, axis: Axis) {
        if self.focused_float() {
            self.add_float(id);
        } else {
            if let Some(tree) = &mut self.tree {
                let target = self
                    .focus
                    .filter(|id| tree.leaves().contains(id))
                    .unwrap_or(tree.leaves()[0]);
                tree.split(target, id, axis);
            } else {
                self.tree = Some(Tree::Leaf(id));
            }
            self.focus = Some(id);
        }
    }
    pub fn cycle(&self, id: Id, backwards: bool) -> Option<Id> {
        let mut ids = if self.show_floats && self.floats.iter().any(|f| f.id == id) {
            self.floats.iter().map(|f| f.id).collect()
        } else {
            self.tree.as_ref().map(Tree::leaves).unwrap_or_default()
        };
        ids.sort_unstable();
        let index = ids.iter().position(|i| *i == id)?;
        (ids.len() > 1)
            .then(|| ids[(index + if backwards { ids.len() - 1 } else { 1 }) % ids.len()])
    }
    pub fn remap(&mut self, ids: &std::collections::BTreeMap<Id, Id>) {
        if let Some(t) = &mut self.tree {
            t.remap(ids);
        }
        for f in &mut self.floats {
            f.id = ids[&f.id];
        }
        self.focus = self.focus.map(|id| ids[&id]);
    }
    pub fn neighbor(&self, id: Id, direction: &str) -> Option<Id> {
        let mut rects = vec![];
        let floating = self.show_floats && self.floats.iter().any(|f| f.id == id);
        if let Some(t) = self.tree.as_ref().filter(|_| !floating) {
            t.rects(
                Rect {
                    x: 0.,
                    y: 0.,
                    w: 1000.,
                    h: 1000.,
                },
                &mut rects,
            );
        }
        if floating {
            rects.extend(self.floats.iter().map(|f| {
                (
                    f.id,
                    Rect {
                        x: f.rect.x * 1000.,
                        y: f.rect.y * 1000.,
                        w: f.rect.w * 1000.,
                        h: f.rect.h * 1000.,
                    },
                )
            }));
        }
        let r = rects.iter().find(|(i, _)| *i == id)?.1;
        let origin = r;
        let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
        rects
            .into_iter()
            .filter_map(|(i, r)| {
                // A tiled neighbour must overlap the perpendicular axis.
                // Otherwise an offset split could send "left" to the row above.
                if !floating {
                    let overlaps = if matches!(direction, "h" | "l") {
                        r.y < origin.y + origin.h && origin.y < r.y + r.h
                    } else {
                        r.x < origin.x + origin.w && origin.x < r.x + r.w
                    };
                    if !overlaps {
                        return None;
                    }
                }
                let (dx, dy) = (r.x + r.w / 2. - x, r.y + r.h / 2. - y);
                let (along, across) = match direction {
                    "h" => (-dx, dy.abs()),
                    "l" => (dx, dy.abs()),
                    "k" => (-dy, dx.abs()),
                    _ => (dy, dx.abs()),
                };
                if i == id || along <= 0. {
                    return None;
                }
                // Prefer the touching edge, then the closest centre along it.
                let gap = match direction {
                    "h" => origin.x - (r.x + r.w),
                    "l" => r.x - (origin.x + origin.w),
                    "k" => origin.y - (r.y + r.h),
                    _ => r.y - (origin.y + origin.h),
                };
                if floating {
                    Some((i, 0., along + across * 2.))
                } else {
                    Some((i, gap.round(), across))
                }
            })
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
            .map(|(id, _, _)| id)
            .or_else(|| {
                floating
                    .then(|| self.cycle(id, matches!(direction, "h" | "k")))
                    .flatten()
            })
    }
    pub fn new(name: String, id: Id) -> Self {
        Self {
            name,
            tree: Some(Tree::Leaf(id)),
            floats: vec![],
            show_floats: true,
            focus: Some(id),
        }
    }
    pub fn ids(&self) -> Vec<Id> {
        let mut ids = self.tree.as_ref().map(Tree::leaves).unwrap_or_default();
        ids.extend(self.floats.iter().map(|f| f.id));
        ids
    }
    pub fn remove(&mut self, id: Id) {
        let was_float = self.show_floats && self.floats.iter().any(|f| f.id == id);
        self.tree = self.tree.take().and_then(|t| t.remove(id));
        self.floats.retain(|f| f.id != id);
        if self.focus == Some(id) {
            self.focus = if was_float {
                self.floats.last().map(|f| f.id)
            } else {
                None
            }
            .or_else(|| self.tree.as_ref().and_then(|t| t.leaves().first().copied()))
            .or_else(|| {
                self.show_floats
                    .then(|| self.floats.last().map(|f| f.id))
                    .flatten()
            });
        }
    }
    pub fn toggle_float(&mut self, id: Id) {
        if let Some(i) = self.floats.iter().position(|f| f.id == id) {
            self.floats.remove(i);
            if let Some(t) = &mut self.tree {
                let target = t.leaves()[0];
                t.split(target, id, Axis::Vertical);
            } else {
                self.tree = Some(Tree::Leaf(id));
            }
        } else {
            self.tree = self.tree.take().and_then(|t| t.remove(id));
            self.floats.push(Float {
                id,
                positioned: false,
                rect: Rect {
                    x: 0.15,
                    y: 0.15,
                    w: 0.7,
                    h: 0.7,
                },
            });
            self.show_floats = true;
        }
        self.focus = Some(id);
    }
}
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub active: usize,
    pub workspaces: Vec<Workspace>,
}
impl Snapshot {
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_workspace_limit(bytes, MAX_WORKSPACES)
    }
    /// Frontends may support more tabs than the original 16-tab client.
    /// The total number of panes and the input byte limit are unconditional.
    pub fn decode_with_workspace_limit(bytes: &[u8], tabs: usize) -> Result<Self, String> {
        if bytes.len() > 65536 {
            return Err("Layout exceeds 64 KiB".into());
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if value.version != 1
            || value.workspaces.is_empty()
            || value.workspaces.len() > tabs.min(MAX_PANES)
            || value.active >= value.workspaces.len()
        {
            return Err("Unsupported or invalid layout".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for w in &value.workspaces {
            if w.name.len() > 128 || w.tree.as_ref().is_some_and(|t| !t.valid(0)) {
                return Err("Invalid workspace".into());
            }
            for f in &w.floats {
                let r = f.rect;
                if ![r.x, r.y, r.w, r.h].iter().all(|n| n.is_finite())
                    || r.x < 0.
                    || r.y < 0.
                    || r.w < 0.2
                    || r.h < 0.2
                    || r.x + r.w > 1.001
                    || r.y + r.h > 1.001
                {
                    return Err("Invalid floating bounds".into());
                }
            }
            let ids = w.ids();
            if w.focus.is_some_and(|id| !ids.contains(&id)) {
                return Err("Invalid focused pane".into());
            }
            for id in ids {
                if id == 0 || !seen.insert(id) || seen.len() > MAX_PANES {
                    return Err("Duplicate or excessive panes".into());
                }
            }
        }
        Ok(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_pane_rectangles_are_nonnegative_and_stay_inside_the_root() {
        let sizes = [1000., 2560., 108., 30., 8., 4., 1., 0.];
        let tolerance = 0.001;
        for axis in [Axis::Vertical, Axis::Horizontal] {
            for ratio in [0.5, 0.15, 0.85] {
                let mut tree = Tree::Leaf(MAX_PANES as Id);
                for id in (1..MAX_PANES as Id).rev() {
                    tree = Tree::Split {
                        axis,
                        ratio,
                        a: Box::new(Tree::Leaf(id)),
                        b: Box::new(tree),
                    };
                }
                for w in sizes {
                    for h in sizes {
                        let root = Rect {
                            x: 7.,
                            y: 13.,
                            w,
                            h,
                        };
                        let mut panes = Vec::new();
                        tree.rects(root, &mut panes);
                        assert_eq!(panes.len(), MAX_PANES);
                        for (i, &(id, r)) in panes.iter().enumerate() {
                            assert_eq!(id, i as Id + 1);
                            assert!(
                                r.w >= 0. && r.h >= 0.,
                                "{axis:?} ratio {ratio}, root {root:?}, pane {id}: {r:?}"
                            );
                            assert!(r.x >= root.x && r.y >= root.y);
                            assert!(r.x + r.w <= root.x + root.w + tolerance);
                            assert!(r.y + r.h <= root.y + root.h + tolerance);
                            if let Some((_, previous)) = i.checked_sub(1).map(|j| panes[j]) {
                                assert!(match axis {
                                    Axis::Vertical => previous.x + previous.w <= r.x + tolerance,
                                    Axis::Horizontal => previous.y + previous.h <= r.y + tolerance,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn thirty_two_nested_panes_round_trip_and_excess_is_rejected() {
        let mut w = Workspace::new("deep".into(), 1);
        for id in 2..=MAX_PANES as Id {
            assert!(w.tree.as_mut().unwrap().split(id - 1, id, Axis::Vertical));
        }
        let mut snapshot = Snapshot {
            version: 1,
            active: 0,
            workspaces: vec![w],
        };
        let restored = Snapshot::decode(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        assert_eq!(restored.workspaces[0].ids().len(), MAX_PANES);
        snapshot.workspaces[0].add_float(MAX_PANES as Id + 1);
        assert!(Snapshot::decode(&serde_json::to_vec(&snapshot).unwrap()).is_err());
    }
    #[test]
    fn sixteen_workspaces_restore_and_excess_is_rejected() {
        let mut snapshot = Snapshot {
            version: 1,
            active: MAX_WORKSPACES - 1,
            workspaces: (1..=MAX_WORKSPACES as Id)
                .map(|id| Workspace::new(format!("tab {id}"), id))
                .collect(),
        };
        assert!(Snapshot::decode(&serde_json::to_vec(&snapshot).unwrap()).is_ok());
        snapshot
            .workspaces
            .push(Workspace::new("excess".into(), MAX_WORKSPACES as Id + 1));
        assert!(Snapshot::decode(&serde_json::to_vec(&snapshot).unwrap()).is_err());
    }
    #[test]
    fn new_panes_follow_active_layer_and_hidden_floats_do_not_capture_tiling() {
        let mut w = Workspace::new("one".into(), 1);
        w.add_float(2);
        w.insert(3, Axis::Vertical);
        w.insert(4, Axis::Horizontal);
        assert_eq!(w.tree.as_ref().unwrap().leaves(), vec![1]);
        assert_eq!(
            w.floats.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![2, 3, 4]
        );
        assert_eq!(w.focus, Some(4));
        assert_ne!(w.floats[0].rect, w.floats[1].rect);
        w.show_floats = false;
        w.focus = Some(1);
        w.insert(5, Axis::Vertical);
        assert_eq!(w.tree.as_ref().unwrap().leaves(), vec![1, 5]);
        assert_eq!(w.floats.len(), 3);
        assert!(Snapshot::decode(
            &serde_json::to_vec(&Snapshot {
                version: 1,
                active: 0,
                workspaces: vec![w]
            })
            .unwrap()
        )
        .is_ok());
    }
    #[test]
    fn overlapping_float_navigation_cycles_independently_of_paint_order() {
        let mut w = Workspace::new("one".into(), 1);
        for id in 2..=4 {
            w.add_float(id);
        }
        let r = w.floats[0].rect;
        for f in &mut w.floats {
            f.rect = r;
        }
        for direction in ["h", "k", "j", "l"] {
            let mut id = 2;
            let mut visited = std::collections::BTreeSet::new();
            for _ in 0..3 {
                visited.insert(id);
                id = w.neighbor(id, direction).unwrap();
                let index = w.floats.iter().position(|f| f.id == id).unwrap();
                let f = w.floats.remove(index);
                w.floats.push(f);
            }
            assert_eq!(
                visited,
                [2, 3, 4]
                    .into_iter()
                    .collect::<std::collections::BTreeSet<Id>>()
            );
            assert_eq!(id, 2);
        }
        assert_eq!(w.neighbor(1, "l"), None);
    }
    #[test]
    fn exiting_float_keeps_focus_on_remaining_float_before_tiled_panes() {
        let mut w = Workspace::new("one".into(), 1);
        w.add_float(2);
        w.add_float(3);
        w.remove(3);
        assert_eq!(w.focus, Some(2));
        w.remove(2);
        assert_eq!(w.focus, Some(1));
    }
    #[test]
    fn arbitrary_nested_split_collapses_only_closed_leaf() {
        let mut t = Tree::Leaf(1);
        assert!(t.split(1, 2, Axis::Vertical));
        assert!(t.split(2, 3, Axis::Horizontal));
        let t = t.remove(3).unwrap();
        assert_eq!(t.leaves(), vec![1, 2]);
        let mut r = vec![];
        t.rects(
            Rect {
                x: 0.,
                y: 0.,
                w: 1000.,
                h: 500.,
            },
            &mut r,
        );
        assert_eq!(r.len(), 2);
        assert!(r[0].1.w > 490.);
    }
    #[test]
    fn float_dock_preserves_session_identity() {
        let mut w = Workspace::new("one".into(), 7);
        w.toggle_float(7);
        assert!(w.tree.is_none());
        assert_eq!(w.floats[0].id, 7);
        w.toggle_float(7);
        assert_eq!(w.ids(), vec![7]);
        w.remove(7);
        assert!(w.ids().is_empty());
    }
    #[test]
    fn ratios_are_bounded() {
        let mut t = Tree::Leaf(1);
        t.split(1, 2, Axis::Horizontal);
        for _ in 0..100 {
            t.resize(1, 0.1);
        }
        if let Tree::Split { ratio, .. } = t {
            assert_eq!(ratio, 0.85)
        } else {
            panic!()
        }
    }
    #[test]
    fn layout_restore_rejects_duplicate_and_invalid_geometry() {
        let mut s = Snapshot {
            version: 1,
            active: 0,
            workspaces: vec![Workspace::new("one".into(), 1)],
        };
        assert!(Snapshot::decode(&serde_json::to_vec(&s).unwrap()).is_ok());
        s.workspaces.push(Workspace::new("two".into(), 1));
        assert!(Snapshot::decode(&serde_json::to_vec(&s).unwrap()).is_err());
        s.workspaces.pop();
        s.workspaces[0].toggle_float(1);
        s.workspaces[0].floats[0].rect.w = -1.;
        assert!(Snapshot::decode(&serde_json::to_vec(&s).unwrap()).is_err());
    }
    #[test]
    fn nested_drags_use_the_parent_extent_without_cumulative_roundoff() {
        let mut tree = Tree::Leaf(1);
        tree.split(1, 2, Axis::Vertical);
        tree.split(1, 3, Axis::Vertical);
        tree.split(2, 4, Axis::Horizontal);
        let layout = |tree: &Tree| {
            let mut dividers = Vec::new();
            tree.layout(
                Rect {
                    x: 5.,
                    y: 10.,
                    w: 1000.,
                    h: 500.,
                },
                &mut Vec::new(),
                &mut |d| dividers.push(d),
            );
            dividers
        };
        let d = layout(&tree);
        assert_eq!(d.len(), 3);
        assert_eq!((d[2].before, d[2].after), (3, 2));
        assert_eq!(d[2].hit_rect(8.).x, 501.);
        assert_eq!(d[1].hit_rect(8.).y, 256.);
        assert_eq!(d[0].extent(), 498.);
        for i in -100..=100 {
            let delta = i as f32 * 5.;
            tree.drag_divider(d[0], delta);
            assert!(!tree.drag_divider(d[0], delta));
            let now = layout(&tree);
            assert_eq!(now[0].ratio, (0.5 + delta / 498.).clamp(0.15, 0.85));
            assert_eq!((now[1].ratio, now[2].ratio), (0.5, 0.5));
            assert!(tree.valid(0));
        }
        assert!(tree.drag_divider(d[0], 0.));
        assert!(tree.drag_divider(d[1], -50.));
        let saved: Tree = serde_json::from_slice(&serde_json::to_vec(&tree).unwrap()).unwrap();
        assert_eq!(layout(&saved)[1].ratio, 0.4);
        assert!(!tree.drag_divider(d[1], f32::NAN));
        let mut reduced = tree.remove(2).unwrap();
        assert!(!reduced.drag_divider(d[1], 30.));
    }
    #[test]
    fn directional_focus_and_move_preserve_ids() {
        let mut w = Workspace::new("one".into(), 1);
        w.tree.as_mut().unwrap().split(1, 2, Axis::Vertical);
        assert_eq!(w.neighbor(1, "l"), Some(2));
        assert_eq!(w.neighbor(1, "h"), None);
        w.tree.as_mut().unwrap().swap(1, 2);
        assert_eq!(w.neighbor(1, "h"), Some(2));
    }

    #[test]
    fn directional_resize_only_moves_the_requested_split_axis() {
        let mut tree = Tree::Leaf(1);
        tree.split(1, 2, Axis::Vertical);
        tree.split(2, 3, Axis::Horizontal);
        tree.split(2, 4, Axis::Vertical);
        assert!(!tree.shift_edge(99, Axis::Horizontal, 0.1));
        assert!(!tree.shift_edge(1, Axis::Horizontal, 0.1));
        assert!(!tree.shift_edge(3, Axis::Vertical, f32::NAN));
        assert!(tree.shift_edge(2, Axis::Vertical, -0.1));
        assert!(tree.shift_edge(2, Axis::Vertical, 0.1));
        assert!(tree.shift_edge(4, Axis::Horizontal, -0.05));
        let mut dividers = vec![];
        tree.layout(
            Rect {
                x: 0.,
                y: 0.,
                w: 1000.,
                h: 1000.,
            },
            &mut vec![],
            &mut |d| dividers.push((d.before, d.after, d.ratio)),
        );
        assert_eq!(dividers, [(2, 4, 0.6), (4, 3, 0.45), (1, 2, 0.4)]);
    }
}
