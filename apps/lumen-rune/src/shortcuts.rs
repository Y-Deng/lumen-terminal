//! An explicit input mode keeps the second key of a command out of the PTY.
//! Confirmation dialogs and locked input are dispatched first in on_key.
use super::{Axis, Key, KeyEvent, Panel, State, Tx};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) enum Mode {
    Normal,
    Pane,
    Tab,
    Move,
    Resize,
    Locked,
}

impl Mode {
    fn prefix(ch: char, shift: bool, app: bool) -> Option<Self> {
        match ch {
            't' if !shift => Some(Self::Tab),
            'p' if shift || !app => Some(Self::Pane),
            'n' if shift || !app => Some(Self::Resize),
            'h' if shift || !app => Some(Self::Move),
            _ => None,
        }
    }

    pub fn hint(self, floating: bool, wide: bool) -> (&'static str, &'static str) {
        match self {
            Self::Normal => ("", ""),
            Self::Pane if wide => (
                "窗格",
                "N 新建    R 右分    D 下分    H J K L 选择    P 切换    W 浮窗    E 转换    F 聚焦    X 关闭",
            ),
            Self::Pane => (
                "窗格",
                "N R D 新建    H J K L 选择    W E 浮窗    F 聚焦    X 关闭",
            ),
            Self::Tab => ("标签", "H L 切换    N 新建    1–9 跳转    X 关闭"),
            Self::Move if floating => ("移动浮窗", "H J K L 移动    Tab 交换    0 恢复叠放"),
            Self::Move => ("交换窗格", "H J K L 按方向交换    Tab / Shift Tab 顺序交换"),
            Self::Resize if floating => ("调整浮窗", "H L 宽度    K J 高度    + / − 整体缩放"),
            Self::Resize => ("调整分屏", "H J K L 移动分隔线    + / − 放大或缩小"),
            Self::Locked => ("透传中", "按键直接发送给当前程序"),
        }
    }
}

impl State {
    pub(super) fn cancel_prefix(&mut self) {
        if self.mode != Mode::Locked {
            self.mode = Mode::Normal;
        }
    }
    pub(super) fn set_mode(&mut self, mode: Mode) {
        self.ime.cancel();
        self.note = None;
        self.mode = if self.mode == mode {
            Mode::Normal
        } else {
            mode
        };
    }
    pub(super) fn navigate(&mut self, dir: &str) {
        self.stop_reading();
        if let Some(t) = self.tabs.get_mut(self.current) {
            let old = t.ws.focus;
            t.navigate(dir);
            if old != t.ws.focus {
                self.ime.cancel();
            }
        }
    }
    pub(super) fn handle_mode(
        &mut self,
        e: &KeyEvent,
        ch: char,
        dir: Option<&str>,
        tx: &mut Tx,
    ) -> bool {
        let ctrl = e.mods.ctrl || e.mods.cmd;
        let shift = e.mods.shift;
        if ctrl && !e.mods.alt {
            let app = self
                .active()
                .is_some_and(|p| p.alt_screen() || p.core.presentation.capture_keys);
            if let Some(mode) = Mode::prefix(ch, shift, app)
                && (!self.reading || mode == Mode::Tab)
            {
                self.set_mode(mode);
                tx.instant();
                return true;
            }
        }
        let mode = self.mode;
        if mode == Mode::Normal {
            return false;
        }
        if ctrl || e.mods.alt {
            self.cancel_prefix();
            return false;
        }
        tx.instant();
        if matches!(e.key, Key::Escape | Key::Enter) {
            self.cancel_prefix();
            return true;
        }
        let cycle = matches!(e.key, Key::Tab);
        let size = self.body_size.get();
        match mode {
            Mode::Pane => {
                self.cancel_prefix();
                if let Some(d) = dir {
                    self.navigate(d);
                } else if cycle || ch == 'p' {
                    if let Some(t) = self.tabs.get_mut(self.current) {
                        t.cycle(shift);
                    }
                } else {
                    match ch {
                        'n' => self.spawn(false, Axis::Vertical),
                        'r' => self.split(Axis::Vertical),
                        'd' => self.split(Axis::Horizontal),
                        'w' => self.toggle(),
                        'e' => self.move_layer(),
                        'f' => {
                            if let Some(t) = self.tabs.get_mut(self.current) {
                                t.zoom = !t.zoom;
                            }
                        }
                        'x' => {
                            if let Some(id) = self.id() {
                                self.open(Panel::Close(id));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Mode::Tab => {
                self.cancel_prefix();
                match (dir, ch) {
                    (Some("h" | "k"), _) => self.change(-1),
                    (Some("l" | "j"), _) => self.change(1),
                    (_, 'n') => self.spawn(true, Axis::Vertical),
                    (_, 'x') => {
                        if let Some(id) = self.id() {
                            self.open(Panel::CloseTab(id));
                        }
                    }
                    (_, '1'..='9') => self.select(ch as usize - '1' as usize),
                    _ if cycle => self.change(if shift { -1 } else { 1 }),
                    _ => {}
                }
            }
            Mode::Move | Mode::Resize => {
                let Some(t) = self.tabs.get_mut(self.current) else {
                    return true;
                };
                if mode == Mode::Move {
                    if let Some(d) = dir {
                        t.move_pane(d, size);
                    } else if cycle || matches!(ch, 'p' | 'n') {
                        t.swap_next(shift || ch == 'p', size);
                    } else if ch == '0' && t.ws.focused_float() {
                        t.restack();
                    }
                } else if let Some(d) = dir.or(match ch {
                    '+' | '=' => Some("+"),
                    '-' | '_' => Some("-"),
                    _ => None,
                }) {
                    t.resize_pane(d, size);
                }
            }
            Mode::Normal | Mode::Locked => unreachable!(),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tui_keeps_its_own_bindings_and_shift_always_reaches_the_host() {
        for (c, mode) in [('p', Mode::Pane), ('n', Mode::Resize), ('h', Mode::Move)] {
            assert_eq!(Mode::prefix(c, false, false), Some(mode));
            assert_eq!(Mode::prefix(c, false, true), None);
            for app in [true, false] {
                assert_eq!(Mode::prefix(c, true, app), Some(mode));
                assert_eq!(Mode::prefix('t', false, app), Some(Mode::Tab));
                assert_eq!(Mode::prefix('t', true, app), None);
            }
        }
    }
}
