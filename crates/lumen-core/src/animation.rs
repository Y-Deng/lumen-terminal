//! Kitty frame compositing and clock, independently testable without a GPU.
use crate::graphics::number;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
pub type Params = HashMap<String, String>;
fn signed(p: &Params, k: &str, d: i32) -> i32 {
    p.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
}
#[derive(Clone)]
pub struct Frame {
    pub pixels: Vec<u8>,
    pub handle: crate::raster::Image,
    pub gap: i32,
}
impl Frame {
    fn new(w: u32, h: u32, pixels: Vec<u8>, gap: i32) -> Self {
        Self {
            handle: crate::raster::Image::from_rgba(w, h, pixels.clone()),
            pixels,
            gap,
        }
    }
}
pub struct Animation {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Frame>,
    pub current: usize,
    state: u32,
    loops: Option<u32>,
    completed: u32,
    deadline: Instant,
}
impl Animation {
    pub fn new(w: u32, h: u32, pixels: Vec<u8>) -> Self {
        Self {
            width: w,
            height: h,
            frames: vec![Frame::new(w, h, pixels, 0)],
            current: 0,
            state: 1,
            loops: None,
            completed: 0,
            deadline: Instant::now(),
        }
    }
    pub fn bytes(&self) -> usize {
        self.frames.len() * self.width as usize * self.height as usize * 8
    }
    pub fn handle(&self) -> crate::raster::Image {
        self.frames[self.current].handle.clone()
    }
    pub fn add(&mut self, p: &Params, w: u32, h: u32, pixels: Vec<u8>) -> Result<(), String> {
        let x = number(p, "x", 0);
        let y = number(p, "y", 0);
        if x.checked_add(w).is_none_or(|v| v > self.width)
            || y.checked_add(h).is_none_or(|v| v > self.height)
        {
            return Err("EINVAL:frame bounds".into());
        }
        let target = number(p, "r", 0) as usize;
        if target > self.frames.len() || (target == 0 && self.frames.len() >= 128) {
            return Err("EINVAL:frame index/limit".into());
        }
        let mut base = if target > 0 {
            self.frames[target - 1].pixels.clone()
        } else {
            let base = number(p, "c", 0) as usize;
            if base > 0 {
                self.frames
                    .get(base - 1)
                    .ok_or("ENOENT:base frame")?
                    .pixels
                    .clone()
            } else {
                number(p, "Y", 0)
                    .to_be_bytes()
                    .repeat((self.width * self.height) as usize)
            }
        };
        let replace = number(p, "X", 0);
        if replace > 1 {
            return Err("EINVAL:blend mode".into());
        }
        blend(&mut base, self.width, (x, y), &pixels, (w, h), replace == 1);
        let mut gap = signed(
            p,
            "z",
            if target > 0 {
                self.frames[target - 1].gap
            } else {
                40
            },
        );
        if gap == 0 {
            gap = if target > 0 {
                self.frames[target - 1].gap
            } else {
                40
            };
        }
        let frame = Frame::new(self.width, self.height, base, gap);
        if target > 0 {
            self.frames[target - 1] = frame;
        } else {
            self.frames.push(frame);
        }
        Ok(())
    }
    pub fn control(&mut self, p: &Params, now: Instant) -> Result<(), String> {
        let s = number(p, "s", 0);
        let c = number(p, "c", 0) as usize;
        let r = number(p, "r", 0) as usize;
        if s > 3 || c > self.frames.len() || r > self.frames.len() {
            return Err("EINVAL:animation control".into());
        }
        if r > 0 {
            let gap = signed(p, "z", 0);
            if gap != 0 {
                self.frames[r - 1].gap = gap;
            }
        }
        if c > 0 {
            self.current = c - 1;
            self.deadline =
                now + Duration::from_millis(self.frames[self.current].gap.max(0) as u64);
        }
        let v = number(p, "v", 0);
        if v > 0 {
            self.loops = if v == 1 { None } else { Some(v - 1) };
            self.completed = 0;
        }
        if s > 0 {
            if self.state == 1 || s == 1 {
                self.completed = 0;
                self.deadline =
                    now + Duration::from_millis(self.frames[self.current].gap.max(0) as u64);
            }
            self.state = s;
        }
        Ok(())
    }
    pub(crate) fn is_animating(&self) -> bool {
        self.state != 1
            && self.frames.len() >= 2
            && (self.state != 2 || self.current + 1 < self.frames.len())
            && self.frames.iter().any(|f| f.gap > 0)
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.is_animating() {
            return false;
        }
        let before = self.current;
        for _ in 0..self.frames.len() * 2 {
            if now < self.deadline {
                break;
            }
            if self.current + 1 == self.frames.len() {
                if self.state == 2 {
                    break;
                }
                self.completed = self.completed.saturating_add(1);
                if self.loops.is_some_and(|n| self.completed >= n) {
                    self.state = 1;
                    break;
                }
                self.current = 0;
            } else {
                self.current += 1;
            }
            self.deadline += Duration::from_millis(self.frames[self.current].gap.max(0) as u64);
        }
        // Bounded catch-up: never run an unbounded loop after a suspended application.
        if now > self.deadline && self.state == 3 {
            self.deadline =
                now + Duration::from_millis(self.frames[self.current].gap.max(1) as u64);
        }
        before != self.current
    }
    pub fn compose(&mut self, p: &Params) -> Result<(), String> {
        let src = number(p, "r", 0) as usize;
        let dst = number(p, "c", 0) as usize;
        if src == 0 || dst == 0 || src > self.frames.len() || dst > self.frames.len() {
            return Err("ENOENT:frame".into());
        }
        let (sx, sy, dx, dy) = (
            number(p, "X", 0),
            number(p, "Y", 0),
            number(p, "x", 0),
            number(p, "y", 0),
        );
        let (w, h) = (number(p, "w", self.width), number(p, "h", self.height));
        let mode = number(p, "C", 0);
        if w == 0
            || h == 0
            || mode > 1
            || sx.checked_add(w).is_none_or(|v| v > self.width)
            || dx.checked_add(w).is_none_or(|v| v > self.width)
            || sy.checked_add(h).is_none_or(|v| v > self.height)
            || dy.checked_add(h).is_none_or(|v| v > self.height)
        {
            return Err("EINVAL:compose bounds".into());
        }
        if src == dst && sx < dx + w && dx < sx + w && sy < dy + h && dy < sy + h {
            return Err("EINVAL:overlapping composition".into());
        }
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in sy..sy + h {
            let offset = ((y * self.width + sx) * 4) as usize;
            pixels
                .extend_from_slice(&self.frames[src - 1].pixels[offset..offset + (w * 4) as usize]);
        }
        let frame = &mut self.frames[dst - 1];
        blend(
            &mut frame.pixels,
            self.width,
            (dx, dy),
            &pixels,
            (w, h),
            mode == 1,
        );
        frame.handle =
            crate::raster::Image::from_rgba(self.width, self.height, frame.pixels.clone());
        Ok(())
    }
    pub fn delete_frame(&mut self, index: usize) -> Result<bool, String> {
        if index == 0 || index > self.frames.len() {
            return Err("ENOENT:frame".into());
        }
        if self.frames.len() == 1 {
            return Ok(true);
        }
        self.frames.remove(index - 1);
        if self.current >= index - 1 {
            self.current = self.current.saturating_sub(1);
        }
        self.current = self.current.min(self.frames.len() - 1);
        self.deadline =
            Instant::now() + Duration::from_millis(self.frames[self.current].gap.max(0) as u64);
        Ok(false)
    }
}
fn blend(
    dst: &mut [u8],
    stride: u32,
    (x, y): (u32, u32),
    src: &[u8],
    (w, h): (u32, u32),
    replace: bool,
) {
    for row in 0..h {
        for col in 0..w {
            let s = &src[((row * w + col) * 4) as usize..][..4];
            let d = &mut dst[(((y + row) * stride + x + col) * 4) as usize..][..4];
            if replace {
                d.copy_from_slice(s);
                continue;
            }
            let sa = s[3] as u32;
            let da = d[3] as u32;
            let alpha = sa * 255 + da * (255 - sa);
            for k in 0..3 {
                d[k] = if alpha == 0 {
                    0
                } else {
                    ((s[k] as u32 * sa * 255 + d[k] as u32 * da * (255 - sa) + alpha / 2) / alpha)
                        as u8
                };
            }
            d[3] = ((alpha + 127) / 255) as u8;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Params {
        s.split(',')
            .filter_map(|v| v.split_once('='))
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    }
    #[test]
    fn finite_loading_and_gapless_clock() {
        let mut a = Animation::new(1, 1, vec![255, 0, 0, 255]);
        let t = Instant::now();
        a.add(&p("z=40"), 1, 1, vec![0, 255, 0, 255]).unwrap();
        a.control(&p("s=3,v=2"), t).unwrap();
        assert!(a.is_animating());
        a.tick(t);
        assert_eq!(a.current, 1);
        a.tick(t + Duration::from_millis(80));
        assert_eq!(a.state, 1);
        assert!(!a.is_animating());
        assert_eq!(a.current, 1);
        a.control(&p("s=2,c=1"), t).unwrap();
        a.tick(t + Duration::from_secs(1));
        assert_eq!(a.current, 1);
        a.add(&p("z=40"), 1, 1, vec![0, 0, 255, 255]).unwrap();
        a.tick(t + Duration::from_secs(2));
        assert_eq!(a.current, 2);
    }
    #[test]
    fn frame_offsets_alpha_composition_and_deletion() {
        let mut a = Animation::new(2, 1, vec![255, 0, 0, 255, 255, 0, 0, 255]);
        a.add(&p("c=1,x=1"), 1, 1, vec![0, 0, 255, 128]).unwrap();
        assert_eq!(&a.frames[1].pixels[4..], [127, 0, 128, 255]);
        a.compose(&p("r=1,c=2,w=1,h=1,x=1,C=1")).unwrap();
        assert_eq!(&a.frames[1].pixels[4..], [255, 0, 0, 255]);
        assert!(a.compose(&p("r=1,c=1")).is_err());
        assert!(!a.delete_frame(2).unwrap());
        assert!(a.delete_frame(1).unwrap());
    }
}
