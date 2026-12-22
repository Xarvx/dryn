// SPDX-License-Identifier: Zlib

//! Where each glyph image sits inside the GPU texture: rows of shelves.

use std::collections::HashMap;

/// Positions of glyph images in a square texture.
pub(crate) struct Atlas {
    size: u32,
    places: HashMap<u64, (u32, u32)>,
    next_x: u32,
    next_y: u32,
    shelf: u32,
}

impl Atlas {
    pub(crate) fn new(size: u32) -> Self {
        Self {
            size,
            places: HashMap::new(),
            next_x: 0,
            next_y: 0,
            shelf: 0,
        }
    }

    pub(crate) fn size(&self) -> u32 {
        self.size
    }

    pub(crate) fn find(&self, id: u64) -> Option<(u32, u32)> {
        self.places.get(&id).copied()
    }

    /// Reserves room for an image, or `None` when it does not fit.
    pub(crate) fn add(&mut self, id: u64, width: u32, height: u32) -> Option<(u32, u32)> {
        if width > self.size || height > self.size {
            return None;
        }
        if self.next_x + width > self.size {
            self.next_y += self.shelf;
            self.next_x = 0;
            self.shelf = 0;
        }
        if self.next_y + height > self.size {
            return None;
        }
        let place = (self.next_x, self.next_y);
        self.next_x += width;
        self.shelf = self.shelf.max(height);
        self.places.insert(id, place);
        Some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::Atlas;

    #[test]
    fn fills_shelf_by_shelf_without_overlap() {
        let mut atlas = Atlas::new(10);
        assert_eq!(atlas.add(1, 6, 4), Some((0, 0)));
        assert_eq!(atlas.add(2, 4, 5), Some((6, 0)));
        assert_eq!(atlas.add(3, 8, 5), Some((0, 5)));
        assert_eq!(atlas.add(4, 8, 1), None);
        assert_eq!(atlas.add(5, 11, 1), None);
        assert_eq!(atlas.find(2), Some((6, 0)));
        assert_eq!(atlas.find(4), None);
    }
}
