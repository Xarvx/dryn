// SPDX-License-Identifier: Zlib

//! Shaping and measuring with the bundled font.

use dryn_text::TextEngine;

#[test]
fn measures_and_places_glyphs() {
    let mut text = TextEngine::new();
    let one = text.layout("Hola", 20.0, None);
    let two = text.layout("Hola Hola", 20.0, None);
    assert_eq!(one.glyphs.len(), 4);
    // The space has a width but no picture.
    assert_eq!(two.glyphs.len(), 8);
    assert!(two.width > one.width * 2.0);
    assert!((one.height - 28.0).abs() < 0.01, "{}", one.height);
    // The same glyph shares one picture.
    let again = text.layout("Hola", 20.0, None);
    assert_eq!(again.glyphs[0].image.id(), one.glyphs[0].image.id());
    assert!(one.glyphs.iter().all(|g| g.y >= 0 && g.x >= -2));
}

#[test]
fn breaks_lines_and_handles_edges() {
    let mut text = TextEngine::new();
    let narrow = text.layout("uno dos tres cuatro", 20.0, Some(60.0));
    assert!(narrow.height >= 28.0 * 3.0 && narrow.width <= 60.0);
    assert!(text.layout("", 20.0, None).glyphs.is_empty());
    for size in [0.0, -1.0, f32::NAN, 5000.0] {
        assert!(text.layout("a", size, None).glyphs.is_empty());
    }
    // Characters the font lacks show as a box, without failing.
    assert_eq!(text.layout("日", 20.0, None).glyphs.len(), 1);
}
