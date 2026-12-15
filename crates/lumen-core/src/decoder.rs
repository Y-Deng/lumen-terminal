//! Read-side work only. Placement, cursor state, synchronized output, deletion
//! and terminal replies are committed in order by Core on the UI thread.
use super::{decode_kitty, decode_sixel, number, Decoded, Stream, Token, MAX_SEQUENCE};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

pub enum Batch {
    Plain(Vec<u8>),
    Tokens(Vec<Token>),
}

#[derive(Default)]
pub struct Decoder {
    stream: Stream,
    transfer: Option<Vec<u8>>,
    queued: Arc<AtomicUsize>,
}

pub struct Prepared {
    pub(crate) size: usize,
    pub(crate) kitty: Option<Vec<u8>>,
    pub(crate) pixels: Decoded,
    _reservation: Reservation,
}
struct Reservation(Arc<AtomicUsize>, usize);
impl Drop for Reservation {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Ordering::Relaxed);
    }
}

impl Decoder {
    pub fn prepare(&mut self, bytes: Vec<u8>) -> Batch {
        if self.transfer.is_none() && self.stream.is_idle() && !bytes.contains(&27) {
            return Batch::Plain(bytes);
        }
        let tokens = self.stream.feed(&bytes);
        let mut batch = Vec::with_capacity(tokens.len());
        for token in tokens {
            // Only coalesce contiguous, ordinary Kitty continuations. If any
            // control or text intervenes, let Graphics own the pending state.
            if let Some(mut chunks) = self.transfer.take() {
                if let Token::Kitty(v) = &token {
                    if let Some(more) = v.strip_prefix(b"m=1;").or_else(|| v.strip_prefix(b"m=0;"))
                    {
                        if chunks.len() + more.len() <= MAX_SEQUENCE && more.is_ascii() {
                            chunks.extend_from_slice(more);
                            if v[2] == b'1' {
                                self.transfer = Some(chunks);
                            } else {
                                // The retained first header ends with ,m=1;
                                let sep = chunks.iter().position(|&c| c == b';').unwrap();
                                chunks[sep - 1] = b'0';
                                batch.push(self.kitty(chunks));
                            }
                            continue;
                        }
                    }
                }
                batch.push(Token::Kitty(chunks));
            }
            match token {
                Token::Sixel(v) if self.room() => {
                    batch.push(self.decoded(v.len(), None, decode_sixel(&v)))
                }
                Token::Kitty(v) => {
                    let header = v.split(|&c| c == b';').next().unwrap_or_default();
                    if header.ends_with(b",m=1")
                        && header.len() < v.len()
                        && v.is_ascii()
                        && transmits(header)
                    {
                        self.transfer = Some(v);
                    } else {
                        batch.push(self.kitty(v));
                    }
                }
                other => batch.push(other),
            }
        }
        Batch::Tokens(batch)
    }
    fn room(&self) -> bool {
        // At most 16 MiB outstanding plus one maximum-sized decode per reader.
        self.queued.load(Ordering::Relaxed) < 16 * 1024 * 1024
    }
    fn kitty(&self, v: Vec<u8>) -> Token {
        if self.room() {
            if let Some(split) = v.iter().position(|&c| c == b';') {
                let header = &v[..split];
                if transmits(header) && v.is_ascii() {
                    let p: HashMap<String, String> = std::str::from_utf8(header)
                        .unwrap()
                        .split(',')
                        .filter_map(|kv| kv.split_once('='))
                        .map(|(k, v)| (k.into(), v.into()))
                        .collect();
                    if number(&p, "m", 0) == 0
                        && number(&p, "U", 0) == 0
                        && p.get("o").is_none_or(|o| o == "z")
                        && p.get("t").is_none_or(|t| t == "d")
                    {
                        let result = decode_kitty(&p, &v[split + 1..]);
                        return self.decoded(v.len(), Some(v), result);
                    }
                }
            }
        }
        Token::Kitty(v)
    }
    fn decoded(&self, size: usize, kitty: Option<Vec<u8>>, pixels: Decoded) -> Token {
        let bytes = pixels.as_ref().map_or(0, |(_, _, v)| v.len());
        self.queued.fetch_add(bytes, Ordering::Relaxed);
        Token::Prepared(Box::new(Prepared {
            size,
            kitty,
            pixels,
            _reservation: Reservation(self.queued.clone(), bytes),
        }))
    }
}
fn transmits(header: &[u8]) -> bool {
    header.len() <= 1024
        && header
            .split(|&c| c == b',')
            .filter_map(|part| part.strip_prefix(b"a="))
            .all(|a| matches!(a, b"T" | b"t" | b"q" | b"f"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Core;
    #[test]
    fn prepared_images_keep_position_responses_and_frame_order() {
        let bytes=b"\x1b[?2026h\x1b[2;4HA\x1b_Ga=T,f=24,i=7,s=1,v=1,m=1;/w\x1b\\\x1b_Gm=0;AA\x1b\\\x1b[3;1H\x1bPq#1;2;100;0;0~\x1b\\\x1b[?2026l\x1b[6n\x1b_Ga=q,i=42;bad\x1b\\";
        let mut expected = Core::new(30, 10);
        let replies = expected.feed(bytes);
        assert_eq!(expected.graphics.pictures.len(), 2);
        for size in [1, 2, 7, 16, 1024] {
            let mut core = Core::new(30, 10);
            let mut decoder = Decoder::default();
            let mut result = vec![];
            let mut prepared = 0;
            for chunk in bytes.chunks(size) {
                let batch = decoder.prepare(chunk.to_vec());
                if let Batch::Tokens(tokens) = &batch {
                    prepared += tokens
                        .iter()
                        .filter(|t| matches!(t, Token::Prepared(_)))
                        .count();
                }
                result.extend(core.apply_batch(batch));
            }
            assert_eq!(prepared, 3);
            assert_eq!(decoder.queued.load(Ordering::Relaxed), 0);
            assert_eq!(core.plain_text(), expected.plain_text());
            assert_eq!(core.graphics.errors, expected.graphics.errors);
            assert_eq!(replies, result);
            assert_eq!(core.graphics.pictures.len(), 2);
            for (a, b) in core
                .graphics
                .pictures
                .iter()
                .zip(&expected.graphics.pictures)
            {
                assert_eq!((a.row, a.column, a.id), (b.row, b.column, b.id));
                assert_eq!(a.handle.shared_pixels(), b.handle.shared_pixels());
            }
        }
    }
}
