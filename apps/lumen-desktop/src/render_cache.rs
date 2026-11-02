//! GPU handles belong to the view, not the shared terminal model.
use iced::advanced::image::Handle;
use lumen_core::raster::{Image, WeakImage};
use std::collections::HashMap;

#[derive(Default)]
pub struct ImageCache(HashMap<u64, (WeakImage, Handle)>);
impl ImageCache {
    pub fn prune(&mut self) {
        self.0.retain(|_, (source, _)| source.is_alive());
    }
    pub fn get(&mut self, source: &Image) -> Handle {
        self.0
            .entry(source.id())
            .or_insert_with(|| {
                (
                    source.downgrade(),
                    Handle::from_rgba(
                        source.width(),
                        source.height(),
                        bytes::Bytes::from_owner(source.shared_pixels()),
                    ),
                )
            })
            .1
            .clone()
    }
}
pub fn color(rgb: lumen_core::raster::Color) -> iced::Color {
    iced::Color::from_rgb8(rgb.r, rgb.g, rgb.b)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_animation_handles_and_reclaim_deleted_images() {
        let mut cache = ImageCache::default();
        let a = Image::from_rgba(1, 1, vec![0, 0, 0, 255]);
        let b = Image::from_rgba(1, 1, vec![255, 0, 0, 255]);
        let first = cache.get(&a);
        assert_ne!(first, cache.get(&b));
        cache.prune();
        assert_eq!(first, cache.get(&a.clone()));
        drop(a);
        cache.prune();
        assert_eq!(cache.0.len(), 1);
        drop(b);
        cache.prune();
        assert!(cache.0.is_empty());
    }
}
