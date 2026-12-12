use iced::keyboard::{key::Named, Key, Modifiers};

pub fn encode(
    key: &Key,
    text: Option<&str>,
    modifiers: Modifiers,
    application_cursor: bool,
) -> Option<Vec<u8>> {
    let ctrl = modifiers.control();
    let alt = modifiers.alt();
    let shift = modifiers.shift();
    let code = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let mut value = match key.as_ref() {
        Key::Named(Named::Enter) if shift || ctrl => {
            return Some(format!("\x1b[13;{code}u").into_bytes());
        }
        Key::Named(Named::Enter) => "\r".into(),
        Key::Named(Named::Tab) => if shift { "\x1b[Z" } else { "\t" }.into(),
        Key::Named(Named::Backspace) => if ctrl { "\x08" } else { "\x7f" }.into(),
        Key::Named(Named::Escape) => "\x1b".into(),
        Key::Named(
            n @ (Named::ArrowUp
            | Named::ArrowDown
            | Named::ArrowRight
            | Named::ArrowLeft
            | Named::Home
            | Named::End),
        ) => {
            let suffix = match n {
                Named::ArrowUp => 'A',
                Named::ArrowDown => 'B',
                Named::ArrowRight => 'C',
                Named::ArrowLeft => 'D',
                Named::Home => 'H',
                _ => 'F',
            };
            return Some(
                if code > 1 {
                    format!("\x1b[1;{code}{suffix}")
                } else {
                    format!("\x1b{}{suffix}", if application_cursor { 'O' } else { '[' })
                }
                .into_bytes(),
            );
        }
        Key::Named(
            n @ (Named::Insert
            | Named::Delete
            | Named::PageUp
            | Named::PageDown
            | Named::F1
            | Named::F2
            | Named::F3
            | Named::F4
            | Named::F5
            | Named::F6
            | Named::F7
            | Named::F8
            | Named::F9
            | Named::F10
            | Named::F11
            | Named::F12),
        ) => {
            let n = match n {
                Named::Insert => 2,
                Named::Delete => 3,
                Named::PageUp => 5,
                Named::PageDown => 6,
                Named::F1 => 11,
                Named::F2 => 12,
                Named::F3 => 13,
                Named::F4 => 14,
                Named::F5 => 15,
                Named::F6 => 17,
                Named::F7 => 18,
                Named::F8 => 19,
                Named::F9 => 20,
                Named::F10 => 21,
                Named::F11 => 23,
                _ => 24,
            };
            return Some(
                if code > 1 {
                    format!("\x1b[{n};{code}~")
                } else if (11..=14).contains(&n) {
                    format!("\x1bO{}", (b'P' + n - 11) as char)
                } else {
                    format!("\x1b[{n}~")
                }
                .into_bytes(),
            );
        }
        Key::Character(c) if ctrl && c.chars().count() == 1 => {
            let c = c.chars().next()?.to_ascii_uppercase();
            match c {
                ' ' | '@' | '2' => "\0".into(),
                '?' => "\x7f".into(),
                '@'..='_' => ((c as u8 & 31) as char).to_string(),
                _ => return None,
            }
        }
        // Windows can report an Alt shortcut as a key with no text payload.
        Key::Character(c) if alt && !modifiers.logo() && c.len() == 1 => {
            text.filter(|s| !s.is_empty()).unwrap_or(c).to_owned()
        }
        _ => text.filter(|s| !s.is_empty())?.to_owned(),
    };
    if alt {
        value.insert(0, '\x1b');
    }
    Some(value.into_bytes())
}

pub fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    // Do not let clipboard escapes escape bracketed-paste framing.
    let text = text
        .replace('\x1b', "")
        .replace("\r\n", "\n")
        .replace('\n', "\r");
    if bracketed {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

/// Terminal pointer protocol. Shift deliberately keeps local text selection.
pub fn pointer(
    mode: alacritty_terminal::term::TermMode,
    x: u16,
    y: u16,
    button: u8,
    release: bool,
    motion: bool,
    modifiers: Modifiers,
) -> Option<Vec<u8>> {
    use alacritty_terminal::term::TermMode;
    if !mode.intersects(TermMode::MOUSE_MODE)
        || modifiers.shift()
        || (motion && !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION))
    {
        return None;
    }
    let code = u32::from(button)
        + if motion { 32 } else { 0 }
        + if modifiers.alt() { 8 } else { 0 }
        + if modifiers.control() { 16 } else { 0 };
    if mode.contains(TermMode::SGR_MOUSE) {
        return Some(
            format!(
                "\x1b[<{code};{};{}{}",
                u32::from(x) + 1,
                u32::from(y) + 1,
                if release { 'm' } else { 'M' }
            )
            .into_bytes(),
        );
    }
    let code = if release { 3 } else { code };
    if mode.contains(TermMode::UTF8_MOUSE) {
        Some(
            format!(
                "\x1b[M{}{}{}",
                char::from_u32(code + 32)?,
                char::from_u32(u32::from(x) + 33)?,
                char::from_u32(u32::from(y) + 33)?
            )
            .into_bytes(),
        )
    } else {
        Some(vec![
            27,
            b'[',
            b'M',
            (code + 32) as u8,
            (x.min(222) + 33) as u8,
            (y.min(222) + 33) as u8,
        ])
    }
}

pub fn wheel(
    mode: alacritty_terminal::term::TermMode,
    x: u16,
    y: u16,
    lines: i32,
    modifiers: Modifiers,
) -> Option<Vec<u8>> {
    use alacritty_terminal::term::TermMode;
    if lines == 0 || !mode.intersects(TermMode::MOUSE_MODE) || modifiers.shift() {
        return None;
    }
    let button = if lines > 0 { 64 } else { 65 }
        + if modifiers.alt() { 8 } else { 0 }
        + if modifiers.control() { 16 } else { 0 };
    let event = if mode.contains(TermMode::SGR_MOUSE) {
        format!("\x1b[<{button};{};{}M", x + 1, y + 1).into_bytes()
    } else if mode.contains(TermMode::UTF8_MOUSE) {
        let mut s = format!("\x1b[M{}", char::from_u32(button + 32).unwrap());
        s.push(char::from_u32(u32::from(x) + 33).unwrap());
        s.push(char::from_u32(u32::from(y) + 33).unwrap());
        s.into_bytes()
    } else {
        vec![
            27,
            b'[',
            b'M',
            (button + 32) as u8,
            (x.min(222) + 33) as u8,
            (y.min(222) + 33) as u8,
        ]
    };
    Some(event.repeat(lines.unsigned_abs().min(8) as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_press_drag_release_and_shift_selection() {
        use alacritty_terminal::term::TermMode;
        let mode = TermMode::SGR_MOUSE | TermMode::MOUSE_DRAG;
        assert_eq!(
            pointer(mode, 10, 20, 0, false, false, Modifiers::empty()).unwrap(),
            b"\x1b[<0;11;21M"
        );
        assert_eq!(
            pointer(mode, 11, 20, 0, false, true, Modifiers::empty()).unwrap(),
            b"\x1b[<32;12;21M"
        );
        assert_eq!(
            pointer(mode, 11, 20, 0, true, false, Modifiers::empty()).unwrap(),
            b"\x1b[<0;12;21m"
        );
        assert_eq!(
            pointer(
                TermMode::MOUSE_REPORT_CLICK,
                0,
                0,
                2,
                true,
                false,
                Modifiers::empty()
            )
            .unwrap(),
            b"\x1b[M#!!"
        );
        assert!(pointer(mode, 0, 0, 0, false, false, Modifiers::SHIFT).is_none());
        assert!(pointer(
            TermMode::MOUSE_REPORT_CLICK,
            0,
            0,
            0,
            false,
            true,
            Modifiers::empty()
        )
        .is_none());
    }
    #[test]
    fn modified_enter_and_pointer_wheel_are_not_plain_enter_or_arrows() {
        use alacritty_terminal::term::TermMode;
        assert_eq!(
            encode(&Key::Named(Named::Enter), None, Modifiers::SHIFT, false).unwrap(),
            b"\x1b[13;2u"
        );
        assert_eq!(
            encode(&Key::Named(Named::Enter), None, Modifiers::empty(), false).unwrap(),
            b"\r"
        );
        let mode = TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(
            wheel(mode, 19, 4, -2, Modifiers::empty()).unwrap(),
            b"\x1b[<65;20;5M\x1b[<65;20;5M"
        );
        assert!(wheel(mode, 0, 0, 0, Modifiers::empty()).is_none());
        assert!(wheel(mode, 0, 0, 1, Modifiers::SHIFT).is_none());
    }
    #[test]
    fn unicode_and_modified_keys() {
        assert_eq!(
            encode(
                &Key::Character("中".into()),
                Some("中"),
                Modifiers::empty(),
                false
            )
            .unwrap(),
            "中".as_bytes()
        );
        assert_eq!(
            encode(&Key::Character("c".into()), None, Modifiers::CTRL, false).unwrap(),
            vec![3]
        );
        assert_eq!(
            encode(&Key::Character("o".into()), None, Modifiers::ALT, false).unwrap(),
            b"\x1bo"
        );
    }
    #[test]
    fn arrow_modes_and_modifiers() {
        assert_eq!(
            encode(&Key::Named(Named::ArrowUp), None, Modifiers::empty(), true).unwrap(),
            b"\x1bOA"
        );
        assert_eq!(
            encode(&Key::Named(Named::ArrowUp), None, Modifiers::CTRL, false).unwrap(),
            b"\x1b[1;5A"
        );
    }
    #[test]
    fn paste_cannot_break_out_of_brackets() {
        assert_eq!(
            paste("a\x1b[201~\r\nb", true),
            b"\x1b[200~a[201~\rb\x1b[201~"
        );
    }
}
