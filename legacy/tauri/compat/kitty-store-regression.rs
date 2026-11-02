#![allow(dead_code)]
// Execute the real Zellij cache/store and its upstream tests. Only passive
// protocol DTOs are supplied; no cache or graphics implementation is mocked.
mod panes {
    pub mod sixel {
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
        pub struct PixelRect { pub x: usize, pub y: isize, pub width: usize, pub height: usize }
    }
}
mod parser {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum KittyFormat { Rgb24, Rgba32, Png }
    #[derive(Debug, Clone, PartialEq)]
    pub enum KittyErrorCode { Einval, Enoent, Ebadf, Enodata, Enotsupported }
    #[derive(Debug, Clone, PartialEq)]
    pub struct KittyError {
        pub code: KittyErrorCode, pub message: String, pub image_id: Option<u32>,
        pub image_number: Option<u32>, pub placement_id: Option<u32>, pub quiet: u8,
    }
    #[derive(Debug, Clone, PartialEq)]
    pub struct DecodedImage { pub bytes: Vec<u8>, pub width: u32, pub height: u32, pub format: KittyFormat }
}
mod store { include!(env!("LUMEN_ZELLIJ_KITTY_STORE_SOURCE")); }
use store::KittyImageStore;
fn image(store: &mut KittyImageStore) -> u64 {
    store.store_image(parser::DecodedImage {
        bytes: vec![0; 800], width: 20, height: 10, format: parser::KittyFormat::Rgba32,
    }).unwrap()
}
#[cfg(patched)]
fn key(x: usize, width: usize) -> store::KittyVariantKey {
    store::KittyVariantKey {
        dest_cells: (1,1),
        source_rect: panes::sixel::PixelRect {x, y:0, width:10, height:10},
        scaled_px: (width, 20),
    }
}
#[cfg(not(patched))]
fn key(_x: usize, _width: usize) -> (u16,u16) { (1,1) }
#[test]
fn same_cell_size_distinct_crops_keep_distinct_pixels_and_base64() {
    let mut store = KittyImageStore::default();
    let id = image(&mut store);
    let left = vec![255,0,0,255];
    let right = vec![0,0,255,255];
    store.add_scaled_variant(id, key(0,10), left.clone());
    let encoded_left = store.base64_for(id, Some(key(0,10))).unwrap();
    store.add_scaled_variant(id, key(10,10), right.clone());
    assert_eq!(store.scaled_variant(id, key(0,10)).unwrap(), left);
    assert_eq!(store.scaled_variant(id, key(10,10)).unwrap(), right);
    assert_eq!(store.base64_for(id, Some(key(0,10))).unwrap(), encoded_left);
    assert_ne!(store.base64_for(id, Some(key(10,10))).unwrap(), encoded_left);
}
#[test]
fn font_zoom_with_unchanged_cell_count_keeps_distinct_pixel_variants() {
    let mut store = KittyImageStore::default();
    let id = image(&mut store);
    store.add_scaled_variant(id, key(0,10), vec![1;800]);
    store.add_scaled_variant(id, key(0,12), vec![2;960]);
    assert_eq!(store.scaled_variant(id, key(0,10)).unwrap(), vec![1;800]);
    assert_eq!(store.scaled_variant(id, key(0,12)).unwrap(), vec![2;960]);
}
