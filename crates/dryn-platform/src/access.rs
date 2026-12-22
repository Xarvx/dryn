// SPDX-License-Identifier: Zlib

//! Tells screen readers what the window has, through `AccessKit`.

use std::collections::HashMap;

use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Rect, TextDirection, TextPosition,
    TextSelection, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_winit::Adapter;
use dryn_core::{Area, Event, FieldText, Letter, Piece, Request, Role, Semantic, Semantics};

const ROOT: NodeId = NodeId(0);

/// Every role, with the number it has in the ids.
const ROLES: [Role; 5] = [
    Role::Label,
    Role::Button,
    Role::TextField,
    Role::TextArea,
    Role::Scroll,
];

/// A widget: its role and its place among those that have it. Widgets are found again by it, so
/// it stays the same when others with another role come and go.
type Place = (Role, usize);

/// The id of a widget, or of a piece of its text.
fn id((role, nth): Place, piece: Option<usize>) -> NodeId {
    let number = |n: usize| u64::try_from(n).unwrap_or(0) & 0x0FFF_FFFF;
    let role = ROLES.iter().position(|r| *r == role).unwrap_or(0) + 1;
    let piece = piece.map_or(0, |piece| number(piece) + 1);
    NodeId(number(role) << 57 | number(nth) << 29 | piece)
}

/// The widget and the piece of text of an id. Nothing if it is the window.
fn place(NodeId(id): NodeId) -> Option<(Place, Option<usize>)> {
    let number = |n: u64| usize::try_from(n).ok();
    let role = number(id >> 57)?.checked_sub(1)?;
    let nth = number(id >> 29 & 0x0FFF_FFFF)?;
    let piece = number(id & 0x1FFF_FFFF)?.checked_sub(1);
    Some(((*ROLES.get(role)?, nth), piece))
}

fn bounds(area: Area) -> Rect {
    Rect {
        x0: f64::from(area.x),
        y0: f64::from(area.y),
        x1: f64::from(area.x + area.width),
        y1: f64::from(area.y + area.height),
    }
}

/// Where the letters of a piece are, if they all go in one direction. Otherwise a reader goes
/// through them without showing where it is.
fn set_letters(node: &mut Node, piece: &Piece) {
    let ordered = |after: fn(&Letter, &Letter) -> bool| {
        let pairs = piece.letters.iter().zip(piece.letters.iter().skip(1));
        pairs.into_iter().all(|(a, b)| after(a, b))
    };
    let area = piece.area;
    let positions: Vec<f32> = if ordered(|a, b| a.x <= b.x) {
        node.set_text_direction(TextDirection::LeftToRight);
        piece.letters.iter().map(|l| l.x - area.x).collect()
    } else if ordered(|a, b| a.x >= b.x) {
        node.set_text_direction(TextDirection::RightToLeft);
        let right = area.x + area.width;
        let from_right = piece.letters.iter().map(|l| right - l.x - l.width);
        from_right.collect()
    } else {
        return;
    };
    node.set_character_positions(positions);
    let widths = piece.letters.iter().map(|l| l.width);
    node.set_character_widths(widths.collect::<Vec<_>>());
}

/// The nodes of the text of a field.
fn pieces(place: Place, text: &FieldText, nodes: &mut Vec<(NodeId, Node)>) {
    let continues = |i: usize| text.pieces.get(i).is_some_and(|p| p.continues);
    for (i, piece) in text.pieces.iter().enumerate() {
        let mut node = Node::new(accesskit::Role::TextRun);
        node.set_bounds(bounds(piece.area));
        node.set_value(piece.text.as_str());
        let lengths = piece.letters.iter().map(|l| l.len);
        node.set_character_lengths(lengths.collect::<Vec<_>>());
        let words = piece.letters.iter().enumerate().filter(|(_, l)| l.word);
        let words = words.filter_map(|(at, _)| u8::try_from(at).ok());
        node.set_word_starts(words.collect::<Vec<_>>());
        set_letters(&mut node, piece);
        if piece.continues {
            node.set_previous_on_line(id(place, i.checked_sub(1)));
        }
        if continues(i + 1) {
            node.set_next_on_line(id(place, Some(i + 1)));
        }
        nodes.push((id(place, Some(i)), node));
    }
}

/// The piece and the letter where a byte of the text is.
fn position(place: Place, text: &FieldText, byte: usize) -> TextPosition {
    let mut start = 0;
    let mut found = (0, 0);
    for (i, piece) in text.pieces.iter().enumerate() {
        if start > byte {
            break;
        }
        let mut at = start;
        let before = piece.letters.iter().take_while(|l| {
            at += usize::from(l.len);
            at <= byte
        });
        found = (i, before.count());
        start += piece.text.len();
    }
    TextPosition {
        node: id(place, Some(found.0)),
        character_index: found.1,
    }
}

fn widget(place: Place, entry: &Semantic, text: Option<&FieldText>) -> Node {
    let role = match entry.role {
        Role::Label => accesskit::Role::Label,
        Role::Button => accesskit::Role::Button,
        Role::TextField => accesskit::Role::TextInput,
        Role::TextArea => accesskit::Role::MultilineTextInput,
        Role::Scroll => accesskit::Role::ScrollView,
    };
    let mut node = Node::new(role);
    node.set_bounds(bounds(entry.area));
    if let Some(lang) = &entry.lang {
        node.set_language(lang.as_str());
    }
    if let Some(words) = &entry.placeholder {
        node.set_placeholder(words.as_str());
    }
    match entry.role {
        Role::Label => node.set_value(entry.name.as_str()),
        _ if entry.name.is_empty() => {}
        _ => node.set_label(entry.name.as_str()),
    }
    match entry.role {
        Role::Label => {}
        Role::Button => {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        Role::TextField | Role::TextArea => {
            for action in [
                Action::Focus,
                Action::SetTextSelection,
                Action::ReplaceSelectedText,
                Action::SetValue,
            ] {
                node.add_action(action);
            }
        }
        Role::Scroll => node.set_clips_children(),
    }
    if entry.parent.is_some() {
        node.add_action(Action::ScrollIntoView);
    }
    if let Some(text) = text {
        let ids = (0..text.pieces.len()).map(|i| id(place, Some(i)));
        node.set_children(ids.collect::<Vec<_>>());
        if let Some((anchor, caret)) = text.selection {
            node.set_text_selection(TextSelection {
                anchor: position(place, text, anchor),
                focus: position(place, text, caret),
            });
        }
    }
    node
}

/// All the nodes of a window, and the one that has the keyboard.
fn nodes(title: &str, semantics: &Semantics) -> (Vec<(NodeId, Node)>, NodeId) {
    let mut counts = HashMap::new();
    let mut places: Vec<Place> = Vec::with_capacity(semantics.entries.len());
    for entry in &semantics.entries {
        let nth = counts.entry(entry.role).or_insert(0);
        places.push((entry.role, *nth));
        *nth += 1;
    }
    let mut window = Node::new(accesskit::Role::Window);
    window.set_label(title);
    let mut inside: Vec<Vec<NodeId>> = vec![Vec::new(); places.len()];
    let mut top = Vec::new();
    let mut focus = ROOT;
    for (entry, place) in semantics.entries.iter().zip(&places) {
        let id = id(*place, None);
        let around = entry.parent.and_then(|parent| inside.get_mut(parent));
        around.unwrap_or(&mut top).push(id);
        if entry.focused {
            focus = id;
        }
    }
    window.set_children(top);
    let mut all = vec![(ROOT, window)];
    let mut texts = semantics.texts.iter().peekable();
    let entries = semantics.entries.iter().zip(places).zip(inside);
    for (i, ((entry, place), inside)) in entries.enumerate() {
        let text = texts.next_if(|text| text.entry == i);
        let mut node = widget(place, entry, text);
        if !inside.is_empty() {
            node.set_children(inside);
        }
        all.push((id(place, None), node));
        if let Some(text) = text {
            pieces(place, text, &mut all);
        }
    }
    (all, focus)
}

/// What screen readers know about the window. It costs nothing until one asks.
#[derive(Default)]
struct Known {
    /// Nothing until the whole tree has been sent.
    nodes: HashMap<NodeId, Node>,
}

impl Known {
    /// What changed since the last time.
    fn update(&mut self, title: &str, semantics: &Semantics) -> TreeUpdate {
        let (mut nodes, focus) = nodes(title, semantics);
        let first = self.nodes.is_empty();
        let mut known = std::mem::take(&mut self.nodes);
        nodes.retain(|(id, node)| {
            let same = known.remove(id).is_some_and(|before| before == *node);
            self.nodes.insert(*id, node.clone());
            !same
        });
        TreeUpdate {
            nodes,
            tree: first.then(|| TreeInfo {
                root: ROOT,
                toolkit_name: Some("Dryn".to_owned()),
                toolkit_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            tree_id: TreeId::ROOT,
            focus,
        }
    }

    /// The byte of the text of a field where a position is.
    fn byte(&self, field: Place, position: TextPosition) -> Option<usize> {
        let (owner, Some(piece)) = place(position.node)? else {
            return None;
        };
        if owner != field {
            return None;
        }
        let lengths = |piece| {
            let node = self.nodes.get(&id(field, Some(piece)));
            node.map_or(&[][..], Node::character_lengths)
        };
        let before = (0..piece).flat_map(lengths);
        let here = lengths(piece).iter().take(position.character_index);
        Some(before.chain(here).map(|len| usize::from(*len)).sum())
    }

    /// The event that a request means for the app.
    fn event(&self, request: ActionRequest) -> Option<Event> {
        let (target, _) = place(request.target_node)?;
        let asked = match (request.action, request.data) {
            (Action::Click, _) => Request::Press,
            (Action::Focus, _) => Request::Focus,
            (Action::ScrollIntoView, _) => Request::Show,
            (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => {
                Request::Insert(text.into())
            }
            (Action::SetValue, Some(ActionData::Value(text))) => Request::SetText(text.into()),
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(to))) => Request::Select {
                anchor: self.byte(target, to.anchor)?,
                caret: self.byte(target, to.focus)?,
            },
            _ => return None,
        };
        Some(Event::Request {
            role: target.0,
            nth: target.1,
            request: asked,
        })
    }
}

/// The connection of a window with the screen readers.
pub(crate) struct Access {
    adapter: Adapter,
    known: Known,
}

impl Access {
    /// The window must not have been shown yet.
    pub(crate) fn new(adapter: Adapter) -> Self {
        Self {
            adapter,
            known: Known::default(),
        }
    }

    /// The system tells the adapter about the window: it must know every event.
    pub(crate) fn process(
        &mut self,
        window: &winit::window::Window,
        event: &winit::event::WindowEvent,
    ) {
        self.adapter.process_event(window, event);
    }

    /// Sends what changed. `semantics` is only asked for if somebody listens.
    pub(crate) fn update(&mut self, title: &str, semantics: impl FnOnce() -> Semantics) {
        let known = &mut self.known;
        self.adapter
            .update_if_active(|| known.update(title, &semantics()));
    }

    /// The next update has the whole tree: whoever listens does not know it.
    pub(crate) fn forget(&mut self) {
        self.known = Known::default();
    }

    pub(crate) fn event(&self, request: ActionRequest) -> Option<Event> {
        self.known.event(request)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // Tests fail by panicking.

    use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};

    use super::*;

    struct Nothing;

    impl TreeChangeHandler for Nothing {
        fn node_added(&mut self, _: &NodeRef<'_>) {}
        fn node_updated(&mut self, _: &NodeRef<'_>, _: &NodeRef<'_>) {}
        fn focus_moved(&mut self, _: Option<&NodeRef<'_>>, _: Option<&NodeRef<'_>>) {}
        fn node_removed(&mut self, _: &NodeRef<'_>) {}
    }

    fn entry(role: Role, name: &str, parent: Option<usize>) -> Semantic {
        Semantic {
            role,
            name: name.to_owned(),
            value: None,
            placeholder: None,
            lang: Some("es".to_owned()),
            area: Area {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 20.0,
            },
            focused: role == Role::TextArea,
            parent,
        }
    }

    fn piece(text: &str, continues: bool) -> Piece {
        let mut x = 0.0;
        let letters = text.chars().map(|c| {
            x += 10.0;
            Letter {
                len: u8::try_from(c.len_utf8()).unwrap(),
                x: x - 10.0,
                width: 10.0,
                word: x < 11.0,
            }
        });
        Piece {
            text: text.to_owned(),
            area: Area::default(),
            letters: letters.collect(),
            continues,
        }
    }

    fn window(selection: (usize, usize)) -> Semantics {
        Semantics {
            entries: vec![
                entry(Role::Label, "Título", None),
                entry(Role::Scroll, "", None),
                entry(Role::Button, "Guardar", Some(1)),
                entry(Role::TextArea, "Nota", Some(1)),
            ],
            texts: vec![FieldText {
                entry: 3,
                pieces: vec![piece("añ", false), piece("o\n", true), piece("", false)],
                selection: Some(selection),
            }],
        }
    }

    #[test]
    fn a_reader_gets_the_tree_and_then_only_the_changes() {
        let mut known = Known::default();
        let mut tree = Tree::new(known.update("App", &window((0, 4))), true);
        let state = tree.state();
        let focus = state.focus().unwrap();
        assert_eq!(focus.label().as_deref(), Some("Nota"));
        assert_eq!(focus.document_range().text(), "año\n");
        assert_eq!(focus.text_selection().unwrap().text(), "año");
        let scroll = focus.parent().unwrap();
        assert_eq!(scroll.children().count(), 2);
        assert_eq!(scroll.parent().unwrap().label().as_deref(), Some("App"));

        let none = known.update("App", &window((0, 4)));
        assert_eq!((none.nodes.len(), none.tree.is_none()), (0, true));
        let moved = known.update("App", &window((5, 5)));
        assert_eq!(moved.nodes.len(), 1);
        tree.update_and_process_changes(moved, &mut Nothing);
        let focus = tree.state().focus().unwrap();
        let caret = focus.text_selection_focus().unwrap();
        assert!(caret.is_document_end());

        let mut fewer = window((5, 5));
        fewer.entries.remove(2);
        fewer.texts[0].entry = 2;
        let update = known.update("App", &fewer);
        // Only the scroll has changed: the field keeps its place.
        assert_eq!(update.nodes.len(), 1);
        tree.update_and_process_changes(update, &mut Nothing);
        assert!(tree.state().focus().is_some());
    }

    #[test]
    fn requests_find_their_widget() {
        let mut known = Known::default();
        known.update("App", &window((0, 0)));
        let ask = |known: &Known, action, target_node, data| {
            known.event(ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node,
                data,
            })
        };
        let press = ask(&known, Action::Click, id((Role::Button, 0), None), None);
        let expected = Event::Request {
            role: Role::Button,
            nth: 0,
            request: Request::Press,
        };
        assert_eq!(press, Some(expected));
        let area = (Role::TextArea, 0);
        let text = &window((0, 0)).texts[0];
        for (anchor, caret) in [(0, 1), (3, 5), (4, 0)] {
            let selection = TextSelection {
                anchor: position(area, text, anchor),
                focus: position(area, text, caret),
            };
            let data = Some(ActionData::SetTextSelection(selection));
            let event = ask(&known, Action::SetTextSelection, id(area, None), data);
            let request = Request::Select { anchor, caret };
            let expected = Event::Request {
                role: Role::TextArea,
                nth: 0,
                request,
            };
            assert_eq!(event, Some(expected));
        }
        assert_eq!(ask(&known, Action::Click, ROOT, None), None);
    }
}
