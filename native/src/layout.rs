use serde::{Deserialize, Serialize};
pub type Id = u64;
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
        depth <= 8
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
        match self {
            Self::Leaf(id) => out.push((*id, r)),
            Self::Split { axis, ratio, a, b } => {
                let k = ratio.clamp(0.15, 0.85);
                let (ra, rb) = match axis {
                    Axis::Vertical => (
                        Rect {
                            w: r.w * k - 2.,
                            ..r
                        },
                        Rect {
                            x: r.x + r.w * k + 2.,
                            w: r.w * (1. - k) - 2.,
                            ..r
                        },
                    ),
                    Axis::Horizontal => (
                        Rect {
                            h: r.h * k - 2.,
                            ..r
                        },
                        Rect {
                            y: r.y + r.h * k + 2.,
                            h: r.h * (1. - k) - 2.,
                            ..r
                        },
                    ),
                };
                a.rects(ra, out);
                b.rects(rb, out);
            }
        }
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
        if let Some(t) = &self.tree {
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
        if self.show_floats {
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
        let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
        rects
            .into_iter()
            .filter_map(|(i, r)| {
                let (dx, dy) = (r.x + r.w / 2. - x, r.y + r.h / 2. - y);
                let (along, across) = match direction {
                    "h" => (-dx, dy.abs()),
                    "l" => (dx, dy.abs()),
                    "k" => (-dy, dx.abs()),
                    _ => (dy, dx.abs()),
                };
                (i != id && along > 1.).then_some((i, along + across * 2.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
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
        self.tree = self.tree.take().and_then(|t| t.remove(id));
        self.floats.retain(|f| f.id != id);
        if self.focus == Some(id) {
            self.focus = self.ids().first().copied();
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
        if bytes.len() > 65536 {
            return Err("Layout exceeds 64 KiB".into());
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if value.version != 1
            || value.workspaces.is_empty()
            || value.workspaces.len() > 8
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
                if id == 0 || !seen.insert(id) || seen.len() > 8 {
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
    fn directional_focus_and_move_preserve_ids() {
        let mut w = Workspace::new("one".into(), 1);
        w.tree.as_mut().unwrap().split(1, 2, Axis::Vertical);
        assert_eq!(w.neighbor(1, "l"), Some(2));
        assert_eq!(w.neighbor(1, "h"), None);
        w.tree.as_mut().unwrap().swap(1, 2);
        assert_eq!(w.neighbor(1, "h"), Some(2));
    }
}
