//! Focus follows a successful editor acknowledgement, never a path printed
//! by the shell. The editor and Lcode own file resolution and scroll anchors.
use super::{Id, Panel, State, Terminal};
use lumen_core::core::EditorNavigation;

pub(super) struct EditorReturn {
    pub origin: Id,
    ticket: String,
    origin_zoom: bool,
    destination: Option<(Id, bool)>,
}

fn matches_origin(pane: &Terminal, origin: &str) -> bool {
    pane.core.presentation.capture_keys
        && pane
            .media_dir()
            .and_then(|dir| dir.file_name())
            .is_some_and(|name| name == origin)
}

impl State {
    fn tab_for(&self, id: Id) -> Option<usize> {
        self.tabs.iter().position(|t| t.ws.ids().contains(&id))
    }

    pub(super) fn editor_navigation(&mut self, id: Id, event: EditorNavigation) {
        if self.reading
            || self.panel != Panel::Closed
            || !self
                .panes
                .get_mut()
                .get(&id)
                .is_some_and(Terminal::alt_screen)
        {
            return;
        }
        let Some(dest) = self.tab_for(id) else { return };
        match event {
            EditorNavigation::Jumped { origin, ticket } => {
                let Some(source) = self.id().filter(|&src| src != id) else {
                    return;
                };
                if !self
                    .panes
                    .get_mut()
                    .get(&source)
                    .is_some_and(|p| matches_origin(p, &origin))
                {
                    return;
                }
                let origin_zoom = self.tabs[self.current].zoom;
                let t = &self.tabs[dest];
                let destination =
                    t.ws.focus
                        .filter(|_| dest != self.current)
                        .map(|prev| (prev, t.zoom));
                // The TUI keeps a single active return ticket per originating view.
                self.editor_returns.retain(|_, prev| prev.origin != source);
                self.editor_returns.insert(
                    id,
                    EditorReturn {
                        origin: source,
                        ticket,
                        origin_zoom,
                        destination,
                    },
                );
                self.select(dest);
                let tab = &mut self.tabs[dest];
                tab.focus(id);
                // Keep the same-tab origin's PTY dimensions stable while away.
                tab.zoom |= origin_zoom;
            }
            EditorNavigation::Return if self.id() == Some(id) => {
                let Some(jump) = self.editor_returns.remove(&id) else {
                    self.note = Some("当前编辑器没有可返回的来源窗格".into());
                    return;
                };
                let Some(index) = self.tab_for(jump.origin) else {
                    return;
                };
                let Some(dir) = self
                    .panes
                    .get_mut()
                    .get(&jump.origin)
                    .filter(|p| p.core.presentation.capture_keys)
                    .and_then(Terminal::media_dir)
                else {
                    return;
                };
                // Existing clients use this protocol-v1 filename regardless of their implementation.
                let notice = dir.join("lcode-return.json");
                if let Some((prev, zoom)) = jump.destination {
                    let tab = &mut self.tabs[dest];
                    tab.focus(prev);
                    tab.zoom = zoom;
                }
                self.select(index);
                let tab = &mut self.tabs[index];
                tab.focus(jump.origin);
                tab.zoom = jump.origin_zoom;
                if std::fs::write(
                    notice,
                    serde_json::json!({"ticket":jump.ticket}).to_string(),
                )
                .is_err()
                {
                    self.note = Some("已返回来源窗格，无法通知它恢复滚动位置".into());
                }
            }
            EditorNavigation::Return => {}
        }
    }
}
