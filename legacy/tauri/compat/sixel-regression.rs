#![allow(dead_code)]
// Test the actual upstream module/decoder. Only passive geometry/output DTOs
// are supplied locally, avoiding unrelated TUI/plugin test dependencies.
extern crate self as zellij_utils;
pub mod pane_size {
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct SizeInPixels { pub height: usize, pub width: usize }
}
mod output {
    #[derive(Debug, Clone)]
    pub struct SixelImageChunk {
        pub cell_x: usize,
        pub cell_y: usize,
        pub sixel_image_pixel_x: usize,
        pub sixel_image_pixel_y: usize,
        pub sixel_image_pixel_width: usize,
        pub sixel_image_pixel_height: usize,
        pub sixel_image_id: usize,
    }
}
mod sixel { include!(env!("LUMEN_ZELLIJ_SIXEL_SOURCE")); }
use sixel::SixelGrid;
fn image(grid: &mut SixelGrid, id: usize, x: usize, y: usize) {
    grid.start_image(None, vec![], vec![]);
    for b in b"\"1;1;2;6#1;2;100;0;0#1~~" { grid.handle_byte(*b); }
    assert!(grid.end_image(id, x, y).is_some());
}
#[test]
fn replacement_at_nonzero_preview_coordinates_reaps_old_image() {
    let mut grid = SixelGrid::default();
    image(&mut grid, 1, 352, 19);
    image(&mut grid, 2, 352, 19);
    assert_eq!(grid.image_coordinates().count(), 1);
    assert_eq!(grid.drain_image_ids_to_reap(), Some(vec![1]));
}
#[test]
fn partial_overlap_preserves_uncovered_pixels() {
    let mut grid = SixelGrid::default();
    image(&mut grid, 1, 352, 19);
    image(&mut grid, 2, 353, 19);
    assert_eq!(grid.image_coordinates().count(), 2);
    assert!(grid.drain_image_ids_to_reap().is_none());
}
#[test]
fn replacement_at_origin_still_reaps_old_image() {
    let mut grid = SixelGrid::default();
    image(&mut grid, 1, 0, 0);
    image(&mut grid, 2, 0, 0);
    assert_eq!(grid.image_coordinates().count(), 1);
}
fn stored_image(grid: &mut SixelGrid, x: usize) -> usize {
    let id = grid.next_image_id();
    grid.start_image(None, vec![], vec![]);
    for b in b"\"1;1;2;6#1;2;100;0;0#1~~" { grid.handle_byte(*b); }
    let decoded = grid.end_image(id, x, 19).unwrap();
    grid.new_sixel_image(id, decoded);
    if let Some(ids) = grid.drain_image_ids_to_reap() { grid.reap_images(ids); }
    id
}
#[test]
fn repeated_replacement_never_reuses_a_live_or_pending_reap_id() {
    let mut grid = SixelGrid::default();
    let mut ids = std::collections::HashSet::new();
    for _ in 0..8 {
        let id = stored_image(&mut grid, 352);
        assert!(ids.insert(id), "image ID reused after replacement");
        assert_eq!(grid.sixel_image_store.borrow().image_count(), 1);
        assert!(grid.sixel_image_store.borrow_mut().serialize_image(id,0,0,2,6).is_some());
    }
}
#[test]
fn image_ids_are_unique_across_panes_sharing_a_store_after_reaping() {
    let store = std::rc::Rc::new(std::cell::RefCell::new(sixel::SixelImageStore::default()));
    let cell = std::rc::Rc::new(std::cell::RefCell::new(None));
    let mut first = SixelGrid::new(cell.clone(), store.clone());
    let mut second = SixelGrid::new(cell, store);
    let a = stored_image(&mut first, 352);
    let b = stored_image(&mut second, 352);
    first.reap_images(vec![a]);
    let c = stored_image(&mut first, 352);
    assert_ne!(b, c, "new pane image replaced another pane's live pixels");
    assert!(second.sixel_image_store.borrow_mut().serialize_image(b,0,0,2,6).is_some());
}
