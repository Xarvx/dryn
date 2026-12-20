// SPDX-License-Identifier: Zlib

//! Prototype P5: virtualized list. Only visible rows get layout nodes and glyphs.
//!
//! * Row heights live in a Fenwick tree (prefix sums): offset of row `i` and "row at offset `y`" are `O(log n)`.
//! * Unmeasured rows use an estimated height; a row measured by `taffy` replaces its estimate.
//! * Row content comes from a generator function, so item data is not stored.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use p1_render::scene::{Color, Glyph, RoundRect, Scene};
use taffy::prelude::*;

/// Fenwick tree over row heights.
pub struct Heights {
    tree: Vec<f64>,
    values: Vec<f32>,
}

impl Heights {
    /// Creates `n` rows with the estimated height.
    #[must_use]
    pub fn new(n: usize, estimate: f32) -> Self {
        let mut tree = vec![0.0f64; n + 1];
        for i in 1..=n {
            tree[i] += f64::from(estimate);
            let j = i + (i & i.wrapping_neg());
            if j <= n {
                let v = tree[i];
                tree[j] += v;
            }
        }
        Self { tree, values: vec![estimate; n] }
    }

    /// Number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// True if there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Height of row `i`.
    #[must_use]
    pub fn get(&self, i: usize) -> f32 {
        self.values[i]
    }

    /// Sets the height of row `i`.
    pub fn set(&mut self, i: usize, h: f32) {
        let delta = f64::from(h) - f64::from(self.values[i]);
        if delta == 0.0 {
            return;
        }
        self.values[i] = h;
        let mut k = i + 1;
        while k < self.tree.len() {
            self.tree[k] += delta;
            k += k & k.wrapping_neg();
        }
    }

    /// Top offset of row `i` (sum of heights before it).
    #[must_use]
    pub fn offset(&self, i: usize) -> f64 {
        let mut k = i;
        let mut sum = 0.0;
        while k > 0 {
            sum += self.tree[k];
            k -= k & k.wrapping_neg();
        }
        sum
    }

    /// Total height.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.offset(self.len())
    }

    /// Index of the row containing offset `y` (clamped).
    #[must_use]
    pub fn row_at(&self, y: f64) -> usize {
        let n = self.len();
        let (mut pos, mut rem) = (0usize, y.max(0.0));
        let mut step = n.next_power_of_two();
        while step > 0 {
            let next = pos + step;
            if next <= n && self.tree[next] <= rem {
                pos = next;
                rem -= self.tree[next];
            }
            step >>= 1;
        }
        pos.min(n.saturating_sub(1))
    }
}

/// Generated content for row `i`.
#[must_use]
pub fn row_text(i: usize) -> (String, String) {
    let words = [
        "build", "fast", "native", "apps", "with", "Dryn", "and", "write", "less", "code", "render", "list", "item",
        "scroll", "smooth", "layout",
    ];
    let mut seed = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let n = 3 + usize::try_from(next() % 26).unwrap_or(0);
    let body: Vec<&str> = (0..n).map(|_| words[usize::try_from(next() % 16).unwrap_or(0)]).collect();
    (format!("Item {i}"), body.join(" "))
}

/// Greedy word wrap: number of lines for `text` at `width`.
fn wrap_lines(font: &fontdue::Font, text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0f32;
    for word in text.split(' ') {
        let w: f32 = word.chars().map(|c| font.metrics(c, size).advance_width).sum();
        let space = font.metrics(' ', size).advance_width;
        if !cur.is_empty() && cur_w + space + w > width {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0.0;
        }
        if !cur.is_empty() {
            cur.push(' ');
            cur_w += space;
        }
        cur.push_str(word);
        cur_w += w;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

const BODY: f32 = 15.0;
const TITLE: f32 = 17.0;
const LINE_H: f32 = 20.0;
const PAD: f32 = 12.0;
const AVATAR: f32 = 40.0;
const TIME_W: f32 = 48.0;

/// The list: viewport, scroll position and caches.
pub struct List {
    /// Row heights.
    pub heights: Heights,
    /// Viewport width in pixels.
    pub width: f32,
    /// Viewport height in pixels.
    pub height: f32,
    /// Scroll offset in pixels.
    pub scroll: f64,
    font: fontdue::Font,
    measured: Vec<bool>,
    glyph_cache: HashMap<(char, u32), (fontdue::Metrics, std::rc::Rc<Vec<u8>>)>,
    /// Layout nodes created in the last frame (for the memory claim).
    pub last_nodes: usize,
    /// Rows measured so far.
    pub measured_count: usize,
}

impl List {
    /// Creates a list of `n` rows.
    #[must_use]
    pub fn new(n: usize, width: f32, height: f32, font: fontdue::Font) -> Self {
        Self {
            heights: Heights::new(n, 64.0),
            width,
            height,
            scroll: 0.0,
            font,
            measured: vec![false; n],
            glyph_cache: HashMap::new(),
            last_nodes: 0,
            measured_count: 0,
        }
    }

    /// Scrolls to the top of row `i` ("jump to index").
    pub fn jump_to(&mut self, i: usize) {
        self.scroll = self.heights.offset(i.min(self.heights.len().saturating_sub(1)));
        self.clamp();
    }

    /// Scrolls by `dy` pixels.
    pub fn scroll_by(&mut self, dy: f64) {
        self.scroll += dy;
        self.clamp();
    }

    fn clamp(&mut self) {
        let max = (self.heights.total() - f64::from(self.height)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    /// Lays out the visible rows with `taffy`, updates measured heights and builds the scene.
    /// Returns the visible range.
    pub fn frame(&mut self) -> (std::ops::Range<usize>, Scene) {
        let n = self.heights.len();
        let first = self.heights.row_at(self.scroll);
        let mut last = first;
        while last < n && self.heights.offset(last) < self.scroll + f64::from(self.height) {
            last += 1;
        }
        let mut scene = Scene {
            width: self.width as u32,
            height: self.height as u32,
            background: Some(Color(255, 255, 255, 255)),
            ..Scene::default()
        };
        let mut nodes = 0usize;
        // Measure rows that were never measured, then re-read the heights.
        for i in first..last {
            if !self.measured[i] {
                let h = self.layout_row(i, None, &mut nodes);
                self.measured[i] = true;
                self.measured_count += 1;
                self.heights.set(i, h);
            }
        }
        // Anchor: keep the first visible row where it was if rows above changed (none here: only visible are measured).
        for i in first..last {
            let top = (self.heights.offset(i) - self.scroll) as f32;
            self.layout_row(i, Some((top, &mut scene)), &mut nodes);
        }
        self.last_nodes = nodes;
        (first..last, scene)
    }

    fn glyph(&mut self, c: char, size: f32) -> (fontdue::Metrics, std::rc::Rc<Vec<u8>>) {
        let key = (c, size.to_bits());
        match self.glyph_cache.entry(key) {
            Entry::Occupied(e) => e.get().clone(),
            Entry::Vacant(v) => {
                let (m, bmp) = self.font.rasterize(c, size);
                v.insert((m, std::rc::Rc::new(bmp))).clone()
            }
        }
    }

    fn put_text(&mut self, scene: &mut Scene, text: &str, size: f32, x: f32, baseline: f32, color: Color) {
        let mut pen = x;
        for ch in text.chars() {
            let (m, bmp) = self.glyph(ch, size);
            if m.width > 0 && m.height > 0 {
                scene.glyphs.push(Glyph {
                    x: (pen + m.xmin as f32).round() as i32,
                    y: (baseline - m.height as f32 - m.ymin as f32).round() as i32,
                    w: m.width as u32,
                    h: m.height as u32,
                    coverage: (*bmp).clone(),
                    color,
                });
            }
            pen += m.advance_width;
        }
    }

    /// Builds a `taffy` tree for row `i`, computes its layout and returns its height.
    /// With `draw`, also adds shapes and text to the scene.
    fn layout_row(&mut self, i: usize, draw: Option<(f32, &mut Scene)>, nodes: &mut usize) -> f32 {
        let (title, body) = row_text(i);
        let text_w = self.width - PAD * 3.0 - AVATAR - TIME_W - PAD;
        let lines = wrap_lines(&self.font, &body, BODY, text_w);
        let mut tree: TaffyTree<()> = TaffyTree::new();
        let fixed = |w: f32, h: f32| Style { size: Size { width: length(w), height: length(h) }, flex_shrink: 0.0, ..Style::default() };
        let avatar = tree.new_leaf(fixed(AVATAR, AVATAR)).unwrap_or_else(|_| unreachable!());
        let t = tree.new_leaf(fixed(text_w, LINE_H)).unwrap_or_else(|_| unreachable!());
        let b = tree
            .new_leaf(fixed(text_w, LINE_H * lines.len().max(1) as f32))
            .unwrap_or_else(|_| unreachable!());
        let col = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    ..Style::default()
                },
                &[t, b],
            )
            .unwrap_or_else(|_| unreachable!());
        let time = tree.new_leaf(fixed(TIME_W, LINE_H)).unwrap_or_else(|_| unreachable!());
        let root = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    gap: Size { width: length(PAD), height: length(0.0) },
                    padding: Rect { left: length(PAD), right: length(PAD), top: length(PAD), bottom: length(PAD) },
                    size: Size { width: length(self.width), height: auto() },
                    ..Style::default()
                },
                &[avatar, col, time],
            )
            .unwrap_or_else(|_| unreachable!());
        *nodes += 6;
        let _ = tree.compute_layout(root, Size::MAX_CONTENT);
        let lr = *tree.layout(root).unwrap_or_else(|_| unreachable!());
        let height = lr.size.height + 1.0; // 1 px separator
        if let Some((top, scene)) = draw {
            let la = *tree.layout(avatar).unwrap_or_else(|_| unreachable!());
            let lc = *tree.layout(col).unwrap_or_else(|_| unreachable!());
            let lt = *tree.layout(time).unwrap_or_else(|_| unreachable!());
            let hue = (i * 47 % 255) as u8;
            scene.rects.push(RoundRect {
                x: la.location.x,
                y: top + la.location.y,
                w: la.size.width,
                h: la.size.height,
                r: AVATAR / 2.0,
                color: Color(hue, 120, 255 - hue, 255),
            });
            scene.rects.push(RoundRect { x: PAD, y: top + height - 1.0, w: self.width - PAD * 2.0, h: 1.0, r: 0.0, color: Color(230, 230, 235, 255) });
            self.put_text(scene, &title, TITLE, lc.location.x, top + lc.location.y + 15.0, Color(17, 24, 39, 255));
            for (n, line) in lines.iter().enumerate() {
                let y = top + lc.location.y + LINE_H + LINE_H * n as f32 + 14.0;
                self.put_text(scene, line, BODY, lc.location.x, y, Color(75, 85, 99, 255));
            }
            self.put_text(scene, "12:30", 13.0, lt.location.x, top + lt.location.y + 14.0, Color(156, 163, 175, 255));
        }
        height
    }
}
