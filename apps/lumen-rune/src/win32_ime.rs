// Also included by the pinned Windows Rune export. A composition may report
// a result string OR individual UTF-16 units. Never insert a second copy if
// a legacy IME reports both for the same conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImeState {
    Disabled,
    Enabled,
    Preedit,
    Result,
    Direct,
    High(u16),
}

impl ImeState {
    pub(crate) fn result(&mut self) -> bool {
        if matches!(self, Self::Disabled | Self::Direct) {
            return false;
        }
        *self = Self::Result;
        true
    }

    pub(crate) fn direct(&mut self, unit: u16) -> Option<char> {
        if matches!(self, Self::Disabled | Self::Result) {
            return None;
        }
        if (0xd800..=0xdbff).contains(&unit) {
            *self = Self::High(unit);
            return None;
        }
        let c = match (*self, unit) {
            (Self::High(h), 0xdc00..=0xdfff) => char::decode_utf16([h, unit]).next()?.ok()?,
            _ => char::from_u32(u32::from(unit))?,
        };
        if c.is_control() {
            return None;
        }
        *self = Self::Direct;
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::ImeState;
    #[test]
    fn direct_input_accepts_surrogates_and_repetitions() {
        let mut phase = ImeState::Enabled;
        let text = "输入，人人𠀋😊";
        assert_eq!(
            text.encode_utf16()
                .filter_map(|u| phase.direct(u))
                .collect::<String>(),
            text
        );
        assert!(!phase.result());
    }
    #[test]
    fn no_fallback_when_result_already_arrived() {
        let mut phase = ImeState::Disabled;
        assert_eq!(phase.direct(65), None);
        phase = ImeState::Preedit;
        assert!(phase.result());
        assert_eq!(phase.direct('汉' as u16), None);
        assert!(phase.result());
        phase = ImeState::Enabled;
        assert_eq!(phase.direct(0xdc00), None);
        assert_eq!(phase.direct(0xd801), None);
        assert_eq!(phase.direct('字' as u16), Some('字'));
    }
}
