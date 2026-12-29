//! Validate the whole snapshot before starting a single PTY. Loading never
//! terminates an existing session, even when the saved layout is at capacity.
use super::{Id, MAX_PANES, State, Tab, preferences};
use lumen_core::layout::Snapshot;
use std::{io::Read, path::Path};

fn decode(bytes: &[u8]) -> Result<Snapshot, &'static str> {
    Snapshot::decode_with_workspace_limit(bytes, MAX_PANES)
        .ok()
        .filter(|s| s.workspaces.iter().all(|w| w.tree.is_some()))
        .ok_or("布局无效或超出上限")
}

fn read(path: &Path) -> Result<Snapshot, &'static str> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "找不到已保存的布局")?
        .take(65537)
        .read_to_end(&mut data)
        .map_err(|_| "读取布局失败")?;
    decode(&data)
}

// Do not consume a slot for the startup shell when restoring a full layout.
// Only the pristine first session may be adopted, and only when needed.
fn reuse_startup(existing: usize, requested: usize, pristine: bool) -> Result<bool, &'static str> {
    if existing + requested <= MAX_PANES {
        Ok(false)
    } else if existing == 1 && pristine && requested == MAX_PANES {
        Ok(true)
    } else {
        Err("会话超过 32 个，请关闭部分窗格或启用启动时恢复")
    }
}

impl State {
    pub(super) fn save_layout(&mut self) {
        let snap = Snapshot {
            version: 1,
            active: self.current,
            workspaces: self.tabs.iter().map(|t| t.ws.clone()).collect(),
        };
        self.note = Some(
            if serde_json::to_vec_pretty(&snap)
                .ok()
                .and_then(|b| decode(&b).ok())
                .is_none()
            {
                "布局不可恢复，已保留原布局"
            } else if preferences::save(&self.prefs.root.join("layout.json"), &snap).is_ok() {
                "已保存布局，仅记录窗格位置"
            } else {
                "保存布局失败"
            }
            .into(),
        );
    }
    pub(super) fn load_layout(&mut self) {
        if let Err(reason) = self.restore() {
            self.note = Some(reason.into());
        }
    }
    fn restore(&mut self) -> Result<(), &'static str> {
        let snapshot = read(&self.prefs.root.join("layout.json"))?;
        let ids: Vec<_> = snapshot.workspaces.iter().flat_map(|w| w.ids()).collect();
        let startup = self.serial == 1
            && self
                .panes
                .get_mut()
                .get(&1)
                .is_some_and(|p| !p.received_input);
        let reuse = reuse_startup(self.panes.get_mut().len(), ids.len(), startup)?;
        let mut map = std::collections::BTreeMap::<Id, Id>::new();
        for id in ids {
            let next = if reuse && map.is_empty() {
                1
            } else {
                self.new_session()
            };
            map.insert(id, next);
        }
        if reuse {
            // The PTY stays alive and is now a leaf of the restored layout.
            self.tabs.clear();
        }
        let active = self.tabs.len() + snapshot.active;
        for mut w in snapshot.workspaces {
            w.remap(&map);
            self.tabs.push(Tab::from(w));
        }
        self.select(active);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::layout::{Axis, Workspace};

    #[test]
    fn every_live_tab_count_round_trips_and_restores_on_startup() {
        for count in 1..=MAX_PANES {
            let s = Snapshot {
                version: 1,
                active: count - 1,
                workspaces: (1..=count as Id)
                    .map(|id| Workspace::new("终端".into(), id))
                    .collect(),
            };
            let encoded = serde_json::to_vec_pretty(&s).unwrap();
            let loaded = decode(&encoded).unwrap();
            assert_eq!(loaded.active, count - 1);
            assert_eq!(loaded.workspaces.len(), count);
            assert_eq!(reuse_startup(0, count, false), Ok(false));
            assert_eq!(reuse_startup(1, count, true), Ok(count == MAX_PANES));
            for existing in 1..=MAX_PANES {
                assert_eq!(
                    reuse_startup(existing, count, false).is_ok(),
                    count + existing <= MAX_PANES
                );
            }
        }
    }

    #[test]
    fn full_nested_layout_survives_pretty_encoding_and_rejects_bad_input() {
        let mut w = Workspace::new("shell".into(), 1);
        for id in 2..=MAX_PANES as Id {
            w.insert(id, Axis::Horizontal);
        }
        let mut s = Snapshot {
            version: 1,
            active: 0,
            workspaces: vec![w],
        };
        let restored = decode(&serde_json::to_vec_pretty(&s).unwrap()).unwrap();
        assert_eq!(restored.workspaces[0].ids().len(), MAX_PANES);
        s.workspaces.push(Workspace::new("overflow".into(), 33));
        assert!(decode(&serde_json::to_vec(&s).unwrap()).is_err());
        assert!(decode(&[0; 65537]).is_err());
        assert!(decode(b"{").is_err());
    }
}
