//! Answer only the new, empty ConPTY's startup query without waiting on the UI.
//! portable-pty enables INHERIT_CURSOR; after its 1 s timeout a late CPR becomes
//! an F3 key in cooked input and PSReadLine consumes the next typed character.
//! Later application queries must still use the real terminal cursor/grid.
#[derive(Default)]
pub struct Startup {
    pending: Vec<u8>,
    done: bool,
}
pub const REPLY: &[u8] = b"\x1b[1;1R\x1b[?62;4;22c";
impl Startup {
    pub fn feed(&mut self, bytes: &[u8]) -> (Vec<u8>, bool) {
        if self.done {
            return (bytes.to_vec(), false);
        }
        const WITH_WINDOW: &[u8] = b"\x1b[1t\x1b[6n\x1b[c";
        const QUERIES: &[u8] = b"\x1b[6n\x1b[c";
        self.pending.extend_from_slice(bytes);
        for prefix in [WITH_WINDOW, QUERIES] {
            if self.pending.starts_with(prefix) {
                self.done = true;
                let mut output = if prefix == WITH_WINDOW {
                    b"\x1b[1t".to_vec()
                } else {
                    Vec::new()
                };
                output.extend_from_slice(&self.pending[prefix.len()..]);
                self.pending.clear();
                return (output, true);
            }
        }
        if WITH_WINDOW.starts_with(&self.pending) || QUERIES.starts_with(&self.pending) {
            return (Vec::new(), false);
        }
        // An unknown startup passes through unchanged; never scan application output.
        self.done = true;
        (std::mem::take(&mut self.pending), false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_only_once_across_all_byte_boundaries() {
        let source = b"\x1b[1t\x1b[6n\x1b[c\x1b[?9001hPS ";
        for boundary in 0..=source.len() {
            let mut h = Startup::default();
            let (mut a, ar) = h.feed(&source[..boundary]);
            let (b, br) = h.feed(&source[boundary..]);
            a.extend(b);
            assert_eq!(a, b"\x1b[1t\x1b[?9001hPS ");
            assert_eq!(usize::from(ar) + usize::from(br), 1);
            assert_eq!(h.feed(b"\x1b[6n"), (b"\x1b[6n".to_vec(), false));
        }
        let mut h = Startup::default();
        assert_eq!(h.feed(b"banner\x1b[6n"), (b"banner\x1b[6n".to_vec(), false));
        let mut h = Startup::default();
        assert_eq!(h.feed(b"\x1b[6n\x1b[c"), (Vec::new(), true));
    }
}
