//! IME input is separate from ordinary keys. Marked text is transient UI:
//! only the selected result goes to the terminal, in one UTF-8 write.
use crate::{
    Id, Panel, State,
    surface::{CH, CW},
};
use lumen_core::core::Core;
use rune::{Color, El, Family, GridRow, Ime, TextStyle, Tx, el, grid};
use std::rc::Rc;
use unicode_width::UnicodeWidthChar;

#[derive(Default)]
pub(super) struct Composition {
    owner: Option<Id>,
    canceled: bool,
    marked: String,
    cursor: usize,
}

impl Composition {
    pub fn cancel(&mut self) {
        if self.owner.is_some() {
            self.marked.clear();
            self.canceled = true;
        }
    }

    fn event(&mut self, active: Option<Id>, event: &Ime) -> Option<Vec<u8>> {
        if self.owner.is_some() && self.owner != active {
            self.cancel();
        }
        match event {
            Ime::Enabled => {
                *self = Self {
                    owner: active,
                    canceled: active.is_none(),
                    ..Self::default()
                };
            }
            Ime::Disabled => *self = Self::default(),
            Ime::Preedit(text, selection, _) => {
                // On Windows GCS_RESULTSTR sends an empty preedit immediately
                // before the commit. Keep the originating pane through that gap.
                if self.owner.is_none() {
                    self.owner = active;
                }
                self.canceled |= active.is_none();
                if !self.canceled {
                    self.marked.clone_from(text);
                    self.cursor = selection.map_or(text.len(), |(_, end)| end.min(text.len()));
                }
            }
            Ime::Commit(text) => {
                let accept = active.is_some() && !self.canceled;
                // Some IMEs commit individual characters between one pair of
                // start/end messages. Keep the owner (and cancellation) until
                // Disabled so the rest of a word cannot cross a focus change.
                self.marked.clear();
                self.cursor = 0;
                if accept && !text.is_empty() {
                    return Some(text.as_bytes().to_vec());
                }
            }
            // ConPTY has no editable surrounding-text range to reconvert.
            Ime::Select(_) => {}
        }
        None
    }

    // Draw on top of the cached grid. Pinyin edits do not invalidate PTY
    // cells. Slide the composing text left at the right edge of a split.
    pub fn overlay(&self, id: Id, core: &Core, scale: f32, family: &'static str) -> Option<El> {
        if self.owner != Some(id) || self.marked.is_empty() {
            return None;
        }
        let content = core.term.renderable_content();
        let pos = content.cursor.point;
        let cols = core.cols as usize;
        let row = (pos.line.0.max(0) as usize + content.display_offset).min(core.rows as usize - 1);
        let (mut width, mut caret) = (0, 0);
        let mut chars = Vec::<(usize, usize, String)>::new();
        for (i, ch) in self.marked.char_indices() {
            let w = ch.width().unwrap_or(0);
            if w > 0 {
                chars.push((width, w, ch.to_string()));
                width += w;
            } else if !ch.is_control()
                && let Some((_, _, last)) = chars.last_mut()
            {
                last.push(ch);
            }
            if i < self.cursor {
                caret = width
            }
        }
        let first = (caret + 1).saturating_sub(cols);
        let n = (width + 1).min(cols);
        let x = pos.column.0.min(cols - n) as f32 * CW * scale;
        let style = TextStyle::new(16. * scale, 400.).mono().lh(CH * scale);
        let wide = TextStyle::new(15. * scale, 400.)
            .family(Family::Named(family))
            .lh(CH * scale);
        let mut run = GridRow::new(" ".repeat(n), vec![], style);
        for (start, w, ch) in chars {
            if start >= first && start + w <= first + n {
                run = run.cell(
                    (start - first) as u16,
                    w as u16,
                    ch,
                    if w > 1 { wide } else { style },
                    Color::srgb(0xf1f6fb),
                );
            }
        }
        let accent = Color::srgb(0x81dfcb);
        Some(
            el().absolute(x, row as f32 * CH * scale)
                .size(n as f32 * CW * scale, CH * scale)
                .fill(Color::srgb(0x233340))
                .clip_rounded(0.)
                .child(grid(n as u16, CW * scale, CH * scale, vec![Rc::new(run)]).absolute(0., 0.))
                .child(
                    el().absolute(0., (CH - 1.) * scale)
                        .size(n as f32 * CW * scale, scale)
                        .fill(accent),
                )
                .child(
                    el().absolute((caret - first) as f32 * CW * scale, 2. * scale)
                        .size(1.5 * scale, (CH - 4.) * scale)
                        .fill(accent),
                ),
        )
    }
}

pub(super) fn handle(s: &mut State, event: &Ime, tx: &mut Tx) -> bool {
    if s.scripted_input() {
        return true;
    }
    if let Some(probe) = s.probe.as_mut() {
        probe.observe_ime(event);
    }
    let target = s.id().filter(|_| !s.reading && s.panel == Panel::Closed);
    if let Some(bytes) = s.ime.event(target, event)
        && let Some(t) = s.active()
    {
        if let Some(g) = &mut t.guest {
            g.append(&String::from_utf8_lossy(&bytes));
        } else {
            t.send(bytes);
        }
        s.cancel_prefix();
    }
    if matches!(event, Ime::Select(_)) {
        return false;
    }
    tx.instant();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rune_routes_composition_and_keeps_an_anchor_when_tui_hides_cursor() {
        use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};
        use std::cell::RefCell;
        #[derive(Default)]
        struct Fixture {
            composition: Composition,
            frames: RefCell<crate::surface::Surface>,
            writes: Vec<Vec<u8>>,
            keys: usize,
        }
        let mut rt = Runtime::new(
            Fixture::default(),
            |s: &Fixture, _: &mut Cx<Fixture>| {
                let mut core = Core::new(20, 4);
                core.feed(b"\x1b[?25l\x1b[2;4H");
                let mut frame = s.frames.borrow_mut().paint(&mut core, 1., true);
                if let Some(el) = s
                    .composition
                    .overlay(1, &core, 1., crate::surface::DEFAULT_FONT)
                {
                    frame = frame.child(el);
                }
                frame
            },
            (180., 80.),
            Env::new(true, 1.),
        );
        rt.hooks.on_ime = Some(|s, event, _| {
            if let Some(bytes) = s.composition.event(Some(1), event) {
                s.writes.push(bytes);
            }
            true
        });
        rt.on_key = Some(|s, _, _| {
            s.keys += 1;
            true
        });
        rt.frame(0.);
        assert!(rt.ime_area().is_some());
        rt.ime(Ime::Enabled);
        rt.ime(mark("zhong'wen"));
        rt.frame(0.);
        assert!(rt.state.writes.is_empty());
        assert_eq!(rt.state.composition.marked, "zhong'wen");
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::NONE,
        });
        rt.ime(mark(""));
        rt.ime(Ime::Commit("中文".into()));
        rt.ime(Ime::Disabled);
        rt.frame(0.);
        assert_eq!(rt.state.writes, ["中文".as_bytes()]);
        assert_eq!(rt.state.keys, 0);
        assert!(rt.state.composition.marked.is_empty());
    }
    fn mark(s: &str) -> Ime {
        Ime::Preedit(s.into(), Some((s.len(), s.len())), vec![])
    }
    #[test]
    fn only_result_is_sent_including_after_empty_preedit() {
        for result in ["你好，世界！", "中英混排 x² = 4", "汉汉", "𠀋😊"] {
            let mut c = Composition::default();
            let mut writes = vec![];
            for event in [
                Ime::Enabled,
                mark("n"),
                mark("ni"),
                mark("ni'hao"),
                mark(""),
                Ime::Commit(result.into()),
                Ime::Disabled,
            ] {
                if let Some(data) = c.event(Some(7), &event) {
                    writes.push(data)
                }
            }
            assert_eq!(writes, [result.as_bytes()]);
            assert!(c.marked.is_empty());
        }
    }
    #[test]
    fn per_character_results_stay_in_the_original_composition_until_disabled() {
        for switch_after_first in [true, false] {
            let mut c = Composition::default();
            c.event(Some(1), &Ime::Enabled);
            c.event(Some(1), &mark("zhong'wen"));
            let first = if switch_after_first { 1 } else { 2 };
            assert_eq!(
                c.event(Some(first), &Ime::Commit("中".into())),
                switch_after_first.then(|| "中".as_bytes().to_vec())
            );
            assert!(c.marked.is_empty());
            assert_eq!(c.event(Some(2), &Ime::Commit("文".into())), None);
            c.event(Some(2), &Ime::Disabled);
            c.event(Some(2), &Ime::Enabled);
            assert_eq!(
                c.event(Some(2), &Ime::Commit("新".into())),
                Some("新".as_bytes().to_vec())
            );
        }
    }
    #[test]
    fn cancellation_or_switched_target_does_not_type_into_a_different_pane() {
        for target in [None, Some(4)] {
            let mut c = Composition::default();
            c.event(Some(2), &mark("zhong"));
            c.event(target, &mark(""));
            assert_eq!(c.event(target, &Ime::Commit("中".into())), None);
            c.event(Some(4), &Ime::Enabled);
            c.event(Some(4), &mark("pin"));
            c.cancel();
            assert_eq!(c.event(Some(4), &Ime::Commit("拼".into())), None);
            c.event(Some(4), &mark("ni"));
            c.event(Some(4), &Ime::Disabled);
            assert!(c.marked.is_empty());
            assert_eq!(c.event(None, &Ime::Commit("读".into())), None);
            assert_eq!(
                c.event(Some(4), &Ime::Commit("。".into())),
                Some("。".as_bytes().to_vec())
            );
        }
    }
}
