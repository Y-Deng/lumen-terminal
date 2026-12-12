use alacritty_terminal::index::{Column, Line};
use lumen_core::{
    core::Core,
    graphics::{Graphics, Picture},
};
use lumen_protocol::PresentationControl;

#[test]
fn mixed_terminal_output_preserves_replies_and_placements_across_chunk_boundaries() {
    let start = serde_json::to_string(&PresentationControl::start(true, 3.)).unwrap();
    for row in [1, 4, 6] {
        for col in [1, 8, 15] {
            let bytes = format!(
                "\x1b[?1049h\x1b[{row};{col}H\x1b_Ga=T,i=41,f=24,s=1,v=1,c=1,r=1,C=1,q=2;AAAA\x1b\\\x1b[6n\
                 \x1b]777;lumen;{start}\x07\x1b[14t\x1b[{};{col}H\x1bPq#1;2;100;0;0!9~\x1b\\\
                 \x1b[c\x1b[{};1H中文🙂 done",
                row + 1,
                row + 2,
            );
            let verify = |parts: &[&[u8]]| {
                let mut core = Core::new(32, 12);
                let responses: Vec<_> = parts.iter().flat_map(|part| core.feed(part)).collect();
                assert_eq!(
                    responses,
                    [
                        format!("\x1b[{row};{col}R").into_bytes(),
                        b"\x1b[4;720;864t".to_vec(),
                        b"\x1b[?62;4;22c".to_vec(),
                    ],
                    "row {row}, column {col}, lengths {:?}",
                    parts.iter().map(|p| p.len()).collect::<Vec<_>>()
                );
                let text_row = &core.term.grid()[Line(row + 1)];
                for (col, glyph) in [(0, '中'), (2, '文'), (4, '🙂'), (7, 'd')] {
                    assert_eq!(text_row[Column(col)].c, glyph);
                }
                assert!(core.presentation.capture_keys);
                let position = |id| {
                    let p = core.graphics.pictures.iter().find(|p| p.id == id).unwrap();
                    (p.row, p.column)
                };
                assert_eq!(core.graphics.pictures.len(), 2);
                assert_eq!(position(41), (row - 1, col - 1));
                assert_eq!(position(0), (row, col - 1));
                core.feed(b"\x1b[?1049l");
                assert!(core.graphics.pictures.is_empty());
                assert!(!core.presentation.capture_keys);
            };
            for cut in 0..=bytes.len() {
                let (a, b) = bytes.as_bytes().split_at(cut);
                verify(&[a, b]);
            }
            verify(&bytes.as_bytes().chunks(1).collect::<Vec<_>>());
        }
    }
}

fn covers(picture: &Picture, col: u16, row: u16) -> bool {
    let x = f32::from(col) + 0.5 - picture.column as f32;
    let y = f32::from(row) + 0.5 - picture.row as f32;
    (picture.left..picture.right.min(picture.cell_width())).contains(&x)
        && (picture.top..picture.bottom.min(picture.cell_height())).contains(&y)
}

#[test]
fn sixel_coverage_only_shrinks_on_resize_and_yazi_blank_overwrites() {
    const ORIGIN_COL: u16 = 2;
    const ORIGIN_ROW: u16 = 1;
    for width in 1..=5u16 {
        for height in 1..=4u16 {
            for visible_cols in 1..=width {
                for visible_rows in 1..=height {
                    let mut core = Core::new(16, 12);
                    core.feed(b"\x1b[?1049h\x1b[2;3H");
                    core.feed(
                        format!(
                            "\x1bPq\"1;1;{};{}#1;2;100;0;0!{}~\x1b\\\
                             \x1b[2;3H\x1b_Ga=T,i=41,f=24,s=1,v=1,c={width},r={height},C=1,q=2;AAAA\x1b\\\x1b[H",
                            9 * width,
                            20 * height,
                            9 * width,
                        )
                        .as_bytes(),
                    );
                    let verify = |core: &Core, cols: u16, rows: u16, cleared: u16| {
                        for y in 0..height {
                            for x in 0..width {
                                assert_eq!(
                                    core.graphics.pictures.iter().any(|p| p.id == 0
                                        && covers(p, ORIGIN_COL + x, ORIGIN_ROW + y)),
                                    x < cols && y < rows && y >= cleared,
                                    "SIXEL {width}x{height}, clip {cols}x{rows}, cleared {cleared}, cell ({x}, {y})"
                                );
                            }
                        }
                        let kitty: Vec<_> = core
                            .graphics
                            .pictures
                            .iter()
                            .filter(|p| p.id == 41)
                            .collect();
                        assert_eq!(kitty.len(), 1);
                        assert_eq!((kitty[0].row, kitty[0].column), (1, 2));
                        assert!(covers(
                            kitty[0],
                            ORIGIN_COL + width - 1,
                            ORIGIN_ROW + height - 1
                        ));
                    };
                    verify(&core, width, height, 0);
                    core.resize(ORIGIN_COL + visible_cols, ORIGIN_ROW + visible_rows);
                    core.resize(16, 12);
                    verify(&core, visible_cols, visible_rows, 0);
                    for y in 0..visible_rows {
                        let text = format!(
                            "\x1b[{};{}H{}",
                            ORIGIN_ROW + y + 1,
                            ORIGIN_COL + 1,
                            " ".repeat(usize::from(visible_cols)),
                        );
                        core.feed(text.as_bytes());
                        verify(&core, visible_cols, visible_rows, y + 1);
                    }
                    assert_eq!(core.graphics.pictures.len(), 1);
                    core.feed(b"\x1b[?1049l");
                    assert!(core.graphics.pictures.is_empty());
                }
            }
        }
    }
}

#[test]
fn sixel_overwrites_at_the_slice_limit_keep_every_kitty_placement() {
    for kitty_count in [56, 12, 1] {
        let mut graphics = Graphics::default();
        graphics.kitty(b"a=t,i=41,f=24,s=1,v=1,q=2;AAAA", 0, 0);
        for placement in 1..=kitty_count {
            graphics.kitty(
                format!("a=p,i=41,p={placement},c=1,r=1,q=2").as_bytes(),
                placement as usize,
                5,
            );
        }
        for col in 0..8 {
            graphics.sixel(b"\"1;1;900;60#1;2;100;0;0!900~", col, 0);
        }
        assert_eq!(graphics.errors, 0);
        let kitty_placements = |graphics: &Graphics| {
            graphics
                .pictures
                .iter()
                .filter(|p| p.id == 41)
                .map(|p| (p.placement, p.handle.id(), p.column, p.row))
                .collect::<Vec<_>>()
        };
        let expected = kitty_placements(&graphics);
        assert_eq!(expected.len(), kitty_count as usize);
        let mut reached_limit = false;
        for column in (8..96).step_by(2) {
            graphics.overwrite_text(1, column, 1);
            assert!(graphics.pictures.len() <= 256);
            reached_limit |= graphics.pictures.len() == 256;
            let actual = kitty_placements(&graphics);
            assert_eq!(
                actual.len(),
                expected.len(),
                "SIXEL erase at column {column} removed unrelated Kitty placements"
            );
            assert_eq!(actual, expected);
            assert!(!graphics
                .pictures
                .iter()
                .any(|p| p.id == 0 && covers(p, column as u16, 1)));
        }
        assert!(reached_limit);
    }
}
