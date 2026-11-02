//! Renderer-neutral immutable pixels. Identity survives cloning and positioning.
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Weak,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
impl Color {
    pub fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}
#[derive(Debug)]
struct Data {
    id: u64,
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}
#[derive(Clone, Debug)]
pub struct Image(Arc<Data>);
pub struct WeakImage(Weak<Data>);
impl WeakImage {
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() > 0
    }
}
impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}
impl Eq for Image {}
impl Image {
    pub fn from_rgba(width: u32, height: u32, pixels: impl Into<Arc<[u8]>>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(Arc::new(Data {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels: pixels.into(),
        }))
    }
    pub fn id(&self) -> u64 {
        self.0.id
    }
    pub fn width(&self) -> u32 {
        self.0.width
    }
    pub fn height(&self) -> u32 {
        self.0.height
    }
    pub fn pixels(&self) -> &[u8] {
        &self.0.pixels
    }
    pub fn shared_pixels(&self) -> Arc<[u8]> {
        self.0.pixels.clone()
    }
    pub fn downgrade(&self) -> WeakImage {
        WeakImage(Arc::downgrade(&self.0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positioning_clones_keep_identity_but_new_animation_pixels_do_not() {
        let a = Image::from_rgba(1, 1, vec![255, 0, 0, 255]);
        let b = a.clone();
        let weak = a.downgrade();
        assert_eq!(a, b);
        assert_ne!(a, Image::from_rgba(1, 1, vec![0, 255, 0, 255]));
        drop(a);
        assert!(weak.is_alive());
        drop(b);
        assert!(!weak.is_alive());
    }
}
