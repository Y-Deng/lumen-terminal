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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_and_control_keys() {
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
