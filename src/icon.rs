//! The tray icon, drawn in code: a white "M" and down arrow on a blue tile.

use tray_icon::Icon;

const GLYPH: [&str; 7] = [
    "#...#...#..",
    "##.##...#..",
    "#.#.#...#..",
    "#...#...#..",
    "#...#.#.#.#",
    "#...#..###.",
    "#...#...#..",
];

const SIZE: usize = 32;

pub fn tray_icon() -> Icon {
    Icon::from_rgba(pixels(), SIZE as u32, SIZE as u32).expect("icon size is fixed")
}

#[cfg(windows)]
pub fn window_icon() -> winit::window::Icon {
    winit::window::Icon::from_rgba(pixels(), SIZE as u32, SIZE as u32).expect("icon size is fixed")
}

fn pixels() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // 11x7 cells: 2px wide, 3px tall, centred.
            let ink = x >= 5
                && y >= 5
                && GLYPH
                    .get((y - 5) / 3)
                    .and_then(|row| row.as_bytes().get((x - 5) / 2))
                    == Some(&b'#');
            let edge = |v: usize| v.min(SIZE - 1 - v);
            let corner = edge(x) + edge(y) < 4;
            rgba.extend_from_slice(match (corner, ink) {
                (true, _) => &[0, 0, 0, 0],
                (_, true) => &[255, 255, 255, 255],
                _ => &[37, 99, 235, 255],
            });
        }
    }
    rgba
}
