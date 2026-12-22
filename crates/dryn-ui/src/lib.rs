// SPDX-License-Identifier: Zlib

//! Widgets and UI tree.
//!
//! The app keeps a state, describes the widgets for that state and changes the state when a
//! widget sends a message. The whole tree is described again after each change; finer updates
//! arrive with the `component` language.

mod element;
mod ui;

pub use dryn_core::{Role, Semantic, Semantics};
pub use dryn_layout::{Align, Direction, Edges, Style};
pub use dryn_render::Color;
pub use element::{Element, button, column, row, scroll, stack, text, text_area, text_field};
pub use ui::Ui;
