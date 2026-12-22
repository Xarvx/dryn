// SPDX-License-Identifier: Zlib

//! Layout of rows, columns and stacks, over `taffy` behind our own interface.
//!
//! Sides are logical (`start`, `end`): in a right-to-left layout the whole result is mirrored
//! (`docs/render-spec.md`).

use taffy::prelude::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, JustifyContent, Line, NodeId,
    Size, TaffyTree, flex, length, line,
};
use taffy::{Overflow, Point, TaffyError, compute_leaf_layout};

/// The direction children follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Axis {
    /// Side by side, from `start` to `end`.
    Row,
    /// Top to bottom.
    #[default]
    Column,
    /// One over another, the last one on top. `align` places them from `start` to `end`, and
    /// `justify` from top to bottom.
    Stack,
}

/// Where things sit along an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// At the start.
    Start,
    /// In the middle.
    Center,
    /// At the end.
    End,
    /// Filling the whole size (across the axis only).
    Stretch,
}

/// Which way the text of the app reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// Left to right.
    #[default]
    LeftToRight,
    /// Right to left.
    RightToLeft,
}

/// Space inside a node, around its children.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edges {
    /// Before the content, where reading starts.
    pub start: f32,
    /// After the content.
    pub end: f32,
    /// Above.
    pub top: f32,
    /// Below.
    pub bottom: f32,
}

/// How a node is sized and how it places its children.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Direction of the children.
    pub axis: Axis,
    /// Space between children.
    pub gap: f32,
    /// Space around them.
    pub padding: Edges,
    /// Placement across the axis.
    pub align: Align,
    /// Placement along the axis.
    pub justify: Align,
    /// Fixed width, or the width its content needs.
    pub width: Option<f32>,
    /// Fixed height, or the height its content needs.
    pub height: Option<f32>,
    /// Share of the free space along the parent's axis.
    pub grow: f32,
    /// Take all the space the parent has left, both along its axis and across it.
    pub fill: bool,
    /// It can be shorter than its children, which keep their height and move inside it.
    pub scroll: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            axis: Axis::Column,
            gap: 0.0,
            padding: Edges::default(),
            align: Align::Stretch,
            justify: Align::Start,
            width: None,
            height: None,
            grow: 0.0,
            fill: false,
            scroll: false,
        }
    }
}

/// A node of the tree to lay out. A leaf with content is measured.
#[derive(Debug, Clone)]
pub struct Node<T> {
    /// Size and placement.
    pub style: Style,
    /// What needs measuring, such as a text.
    pub content: Option<T>,
    /// Children.
    pub children: Vec<Node<T>>,
}

/// Where a node ended up, from the top left corner of the window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Area {
    /// Whether a point is inside.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

fn convert(style: &Style) -> taffy::Style {
    let align = |a: Align| match a {
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
    };
    let justify = match style.justify {
        Align::Start | Align::Stretch => JustifyContent::FLEX_START,
        Align::Center => JustifyContent::CENTER,
        Align::End => JustifyContent::FLEX_END,
    };
    let (align_items, justify_items) = match style.axis {
        Axis::Row | Axis::Column => (align(style.align), AlignItems::STRETCH),
        // In a grid, the first one is from top to bottom.
        Axis::Stack => (align(style.justify), align(style.align)),
    };
    let dimension = |v: Option<f32>| v.map_or_else(Dimension::auto, length);
    taffy::Style {
        display: match style.axis {
            Axis::Stack => Display::Grid,
            Axis::Row | Axis::Column => Display::Flex,
        },
        flex_direction: match style.axis {
            Axis::Row => FlexDirection::Row,
            Axis::Column | Axis::Stack => FlexDirection::Column,
        },
        overflow: Point {
            x: Overflow::Visible,
            y: if style.scroll {
                Overflow::Scroll
            } else {
                Overflow::Visible
            },
        },
        gap: Size {
            width: length(style.gap),
            height: length(style.gap),
        },
        padding: taffy::Rect {
            left: length(style.padding.start),
            right: length(style.padding.end),
            top: length(style.padding.top),
            bottom: length(style.padding.bottom),
        },
        align_items,
        justify_items,
        justify_content: justify,
        size: Size {
            width: dimension(style.width),
            height: dimension(style.height),
        },
        flex_grow: if style.fill {
            style.grow.max(1.0)
        } else {
            style.grow
        },
        align_self: style.fill.then_some(AlignItems::STRETCH),
        justify_self: style.fill.then_some(AlignItems::STRETCH),
        ..taffy::Style::default()
    }
}

/// The style of a node, which also depends on what is around it. `scrolls` says whether
/// something inside can be shorter than its content.
fn placed(style: &Style, parent: Option<&Style>, scrolls: bool) -> taffy::Style {
    let mut made = convert(style);
    if style.axis == Axis::Stack {
        // One cell for everybody.
        made.grid_template_columns = vec![flex(1.0)];
        made.grid_template_rows = vec![flex(1.0)];
    }
    if scrolls {
        // Otherwise it would grow with the content instead of letting it move.
        made.min_size.height = length(0.0);
    }
    if let Some(parent) = parent {
        if parent.axis == Axis::Stack {
            let first = Line {
                start: line(1),
                end: line(2),
            };
            made.grid_row = first.clone();
            made.grid_column = first;
        }
        if parent.scroll {
            made.flex_shrink = 0.0;
        }
    }
    made
}

/// Adds a node and its children. Also returns whether something in it scrolls.
fn build<'a, T>(
    tree: &mut TaffyTree<&'a T>,
    node: &'a Node<T>,
    parent: Option<&Style>,
) -> Result<(NodeId, bool), TaffyError> {
    let mut scrolls = node.style.scroll;
    if let Some(content) = &node.content {
        let style = placed(&node.style, parent, scrolls);
        return Ok((tree.new_leaf_with_context(style, content)?, scrolls));
    }
    let mut children = Vec::with_capacity(node.children.len());
    for child in &node.children {
        let (id, inside) = build(tree, child, Some(&node.style))?;
        children.push(id);
        scrolls |= inside;
    }
    let style = placed(&node.style, parent, scrolls);
    Ok((tree.new_with_children(style, &children)?, scrolls))
}

fn collect<T>(
    tree: &TaffyTree<&T>,
    node: NodeId,
    origin: (f32, f32),
    areas: &mut Vec<Area>,
) -> Result<(), TaffyError> {
    let layout = tree.layout(node)?;
    let area = Area {
        x: origin.0 + layout.location.x,
        y: origin.1 + layout.location.y,
        width: layout.size.width,
        height: layout.size.height,
    };
    areas.push(area);
    for child in tree.children(node)? {
        collect(tree, child, (area.x, area.y), areas)?;
    }
    Ok(())
}

/// Places a tree in a `width` x `height` window. Returns one area per node, parents before
/// their children and children in order.
///
/// `measure` gets a leaf's content and the widest it may be, and returns its width and height.
///
/// # Errors
///
/// Returns the message of the layout library if the tree cannot be laid out.
pub fn compute<T>(
    root: &Node<T>,
    width: f32,
    height: f32,
    direction: Direction,
    mut measure: impl FnMut(&T, Option<f32>) -> (f32, f32),
) -> Result<Vec<Area>, String> {
    let fail = |e: TaffyError| e.to_string();
    let mut tree: TaffyTree<&T> = TaffyTree::new();
    let (top, _) = build(&mut tree, root, None).map_err(fail)?;
    // The root always fills the window.
    let mut style = placed(&root.style, None, false);
    style.size = Size {
        width: length(width),
        height: length(height),
    };
    tree.set_style(top, style).map_err(fail)?;
    let available = Size {
        width: AvailableSpace::Definite(width),
        height: AvailableSpace::Definite(height),
    };
    tree.compute_layout_with_measure(top, available, |inputs, _, content, style| {
        compute_leaf_layout(
            inputs,
            style,
            |_, _| 0.0,
            |known, space| {
                let Some(content) = content else {
                    return Size::ZERO;
                };
                let limit = known.width.or(match space.width {
                    AvailableSpace::Definite(w) => Some(w),
                    AvailableSpace::MinContent => Some(0.0),
                    AvailableSpace::MaxContent => None,
                });
                let (w, h) = measure(content, limit);
                Size {
                    width: known.width.unwrap_or(w),
                    height: known.height.unwrap_or(h),
                }
            },
        )
    })
    .map_err(fail)?;
    let mut areas = Vec::new();
    collect(&tree, top, (0.0, 0.0), &mut areas).map_err(fail)?;
    if direction == Direction::RightToLeft {
        for area in &mut areas {
            area.x = width - area.x - area.width;
        }
    }
    Ok(areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(width: f32) -> Node<f32> {
        Node {
            style: Style::default(),
            content: Some(width),
            children: Vec::new(),
        }
    }

    fn row(direction: Direction) -> Vec<Area> {
        let root = Node {
            style: Style {
                axis: Axis::Row,
                gap: 10.0,
                padding: Edges {
                    start: 5.0,
                    ..Edges::default()
                },
                align: Align::Start,
                ..Style::default()
            },
            content: None,
            children: vec![leaf(30.0), leaf(20.0)],
        };
        compute(&root, 200.0, 100.0, direction, |w, _| (*w, 12.0)).unwrap_or_default()
    }

    #[test]
    fn rows_follow_start_and_mirror_right_to_left() {
        let xs = |areas: Vec<Area>| areas.iter().map(|a| (a.x, a.width)).collect::<Vec<_>>();
        assert_eq!(
            xs(row(Direction::LeftToRight)),
            [(0.0, 200.0), (5.0, 30.0), (45.0, 20.0)]
        );
        assert_eq!(
            xs(row(Direction::RightToLeft)),
            [(0.0, 200.0), (165.0, 30.0), (135.0, 20.0)]
        );
    }

    #[test]
    fn fill_takes_the_space_that_is_left() {
        let mut filling = leaf(30.0);
        filling.style.fill = true;
        let root = Node {
            style: Style {
                align: Align::Center,
                ..Style::default()
            },
            content: None,
            children: vec![leaf(50.0), filling],
        };
        let direction = Direction::LeftToRight;
        let areas = compute(&root, 200.0, 100.0, direction, |w, _| (*w, 12.0)).unwrap_or_default();
        let sizes: Vec<_> = areas.iter().map(|a| (a.width, a.height)).collect();
        assert_eq!(sizes, [(200.0, 100.0), (50.0, 12.0), (200.0, 88.0)]);
    }

    fn group(style: Style, children: Vec<Node<f32>>) -> Node<f32> {
        Node {
            style,
            content: None,
            children,
        }
    }

    fn place(root: &Node<f32>, direction: Direction) -> Vec<Area> {
        compute(root, 200.0, 100.0, direction, |w, _| (*w, 12.0)).unwrap_or_default()
    }

    #[test]
    fn a_stack_puts_its_children_one_over_another() {
        let style = |align, justify| Style {
            axis: Axis::Stack,
            align,
            justify,
            ..Style::default()
        };
        let mut wide = leaf(50.0);
        wide.style.fill = true;
        let root = group(style(Align::End, Align::Center), vec![wide, leaf(20.0)]);
        let areas = place(&root, Direction::LeftToRight);
        assert_eq!((areas[1].width, areas[1].height), (200.0, 100.0));
        assert_eq!((areas[2].x, areas[2].y), (180.0, 44.0));
        assert!(place(&root, Direction::RightToLeft)[2].x.abs() < 0.1);

        // Its size is the largest of its children.
        let inner = group(
            style(Align::Start, Align::Start),
            vec![leaf(50.0), leaf(20.0)],
        );
        let root = group(
            Style {
                align: Align::Start,
                ..Style::default()
            },
            vec![inner],
        );
        let areas = place(&root, Direction::LeftToRight);
        assert_eq!((areas[1].width, areas[1].height), (50.0, 12.0));
    }

    #[test]
    fn what_scrolls_takes_the_space_left_and_its_children_keep_their_size() {
        let scroll = |rows: usize| {
            let rows = (0..rows).map(|_| leaf(30.0)).collect();
            let style = Style {
                scroll: true,
                ..Style::default()
            };
            group(style, vec![group(Style::default(), rows)])
        };
        // Also from inside a row that does not know about it.
        let row = Style {
            axis: Axis::Row,
            ..Style::default()
        };
        let root = |rows| {
            group(
                Style::default(),
                vec![leaf(10.0), group(row.clone(), vec![scroll(rows)])],
            )
        };
        let areas = place(&root(20), Direction::LeftToRight);
        assert_eq!((areas[3].y, areas[3].height), (12.0, 88.0));
        assert!((areas[4].height - 240.0).abs() < 0.1);
        let areas = place(&root(2), Direction::LeftToRight);
        assert!((areas[3].height - 24.0).abs() < 0.1);
    }
}
