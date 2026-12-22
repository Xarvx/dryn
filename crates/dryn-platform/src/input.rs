// SPDX-License-Identifier: Zlib

//! What the keyboard, the pointer and the input methods mean for the widgets.

use dryn_core::{Event, Key, Move};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WinitKey, KeyCode, ModifiersState, NamedKey, PhysicalKey};

/// What one step of the wheel moves, in logical pixels.
const WHEEL_STEP: f32 = 60.0;

/// What to do on a window event.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Input {
    /// Tell the widgets.
    Event(Event),
    /// Give the widgets the text of the clipboard.
    Paste,
}

/// The input that a window event means, if any.
/// Positions and sizes are in physical pixels, `scale` for each logical one.
pub(crate) fn input(event: &WindowEvent, modifiers: ModifiersState, scale: f32) -> Option<Input> {
    let event = match event {
        #[allow(clippy::cast_possible_truncation)] // Window positions are small.
        WindowEvent::CursorMoved { position, .. } => Event::PointerMoved {
            x: position.x as f32,
            y: position.y as f32,
        },
        WindowEvent::CursorLeft { .. } => Event::PointerLeft,
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } => match state {
            ElementState::Pressed => Event::PointerPressed,
            ElementState::Released => Event::PointerReleased,
        },
        #[allow(clippy::cast_possible_truncation)] // Window sizes are small.
        WindowEvent::MouseWheel { delta, .. } => Event::Scroll(match delta {
            MouseScrollDelta::LineDelta(_, y) => -y * WHEEL_STEP * scale,
            MouseScrollDelta::PixelDelta(by) => -by.y as f32,
        }),
        WindowEvent::Ime(ime) => match ime {
            Ime::Preedit(text, part) => Event::Compose {
                text: text.clone(),
                part: *part,
            },
            Ime::Commit(text) => Event::Text(text.clone()),
            Ime::Disabled => Event::Compose {
                text: String::new(),
                part: None,
            },
            Ime::Enabled => return None,
        },
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            let KeyEvent {
                logical_key,
                physical_key,
                text,
                repeat,
                ..
            } = event;
            return key(
                logical_key,
                *physical_key,
                text.as_deref(),
                *repeat,
                modifiers,
            );
        }
        _ => return None,
    };
    Some(Input::Event(event))
}

/// The letter of a shortcut. Keyboards that do not write Latin letters use the place of the key.
fn letter(logical: &WinitKey, physical: PhysicalKey) -> Option<char> {
    if let WinitKey::Character(text) = logical
        && let Some(c) = text.chars().next().filter(char::is_ascii)
    {
        return Some(c.to_ascii_lowercase());
    }
    let PhysicalKey::Code(code) = physical else {
        return None;
    };
    Some(match code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyC => 'c',
        KeyCode::KeyV => 'v',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        _ => return None,
    })
}

fn key(
    logical: &WinitKey,
    physical: PhysicalKey,
    text: Option<&str>,
    repeat: bool,
    modifiers: ModifiersState,
) -> Option<Input> {
    let mac = cfg!(target_os = "macos");
    let (control, alt) = (modifiers.control_key(), modifiers.alt_key());
    // Control and Alt together are AltGr, which writes characters such as `@`.
    let (command, by_word) = if mac {
        (modifiers.super_key(), alt)
    } else {
        (control && !alt, control)
    };
    let shift = modifiers.shift_key();
    let pick = |one: Move, word: Move| if by_word { word } else { one };
    let caret = |to: Move| Event::Caret { to, select: shift };
    let plain = !command && (mac || control || !alt);

    let named = if let WinitKey::Named(named) = logical {
        Some(*named)
    } else {
        None
    };
    let event = match named {
        Some(NamedKey::ArrowLeft) => caret(pick(Move::Left, Move::WordLeft)),
        Some(NamedKey::ArrowRight) => caret(pick(Move::Right, Move::WordRight)),
        Some(NamedKey::Home) => caret(pick(Move::LineStart, Move::Start)),
        Some(NamedKey::End) => caret(pick(Move::LineEnd, Move::End)),
        Some(NamedKey::ArrowUp) => caret(Move::Up),
        Some(NamedKey::ArrowDown) => caret(Move::Down),
        Some(NamedKey::PageUp) => caret(Move::PageUp),
        Some(NamedKey::PageDown) => caret(Move::PageDown),
        Some(NamedKey::Backspace) => Event::Erase(pick(Move::Left, Move::WordLeft)),
        Some(NamedKey::Delete) => Event::Erase(pick(Move::Right, Move::WordRight)),
        Some(NamedKey::Tab) if !repeat && plain => {
            Event::Key(if shift { Key::BackTab } else { Key::Tab })
        }
        // Held down, they write more lines or spaces but do not press a button again.
        Some(NamedKey::Enter) if repeat => Event::Text("\n".to_owned()),
        Some(NamedKey::Enter) => Event::Key(Key::Enter),
        Some(NamedKey::Space) if plain && repeat => Event::Text(" ".to_owned()),
        Some(NamedKey::Space) if plain => Event::Key(Key::Space),
        Some(_) => return None,
        None if command => match letter(logical, physical)? {
            'a' => Event::SelectAll,
            'c' => Event::Copy,
            'x' => Event::Cut,
            'v' => return Some(Input::Paste),
            'z' if shift => Event::Redo,
            'z' => Event::Undo,
            'y' if !mac => Event::Redo,
            _ => return None,
        },
        None => {
            let text = text.filter(|t| plain && !t.is_empty() && !t.contains(char::is_control))?;
            Event::Text(text.to_owned())
        }
    };
    Some(Input::Event(event))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(logical: &str, code: KeyCode, text: Option<&str>, m: ModifiersState) -> Option<Input> {
        let logical = WinitKey::Character(logical.into());
        key(&logical, PhysicalKey::Code(code), text, false, m)
    }

    fn named(key_name: NamedKey, repeat: bool, modifiers: ModifiersState) -> Option<Input> {
        let place = PhysicalKey::Code(KeyCode::F35);
        key(&WinitKey::Named(key_name), place, None, repeat, modifiers)
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn shortcuts_and_letters() {
        let none = ModifiersState::empty();
        let (control, alt) = (ModifiersState::CONTROL, ModifiersState::ALT);
        let shift = ModifiersState::SHIFT;
        let event = |e| Some(Input::Event(e));
        let text = |t: &str| event(Event::Text(t.to_owned()));

        assert_eq!(typed("ñ", KeyCode::Semicolon, Some("ñ"), none), text("ñ"));
        assert_eq!(
            typed("@", KeyCode::Digit2, Some("@"), control | alt),
            text("@")
        );
        assert_eq!(typed("f", KeyCode::KeyF, Some("f"), alt), None);
        assert_eq!(
            typed("v", KeyCode::KeyV, Some("\u{16}"), control),
            Some(Input::Paste)
        );
        assert_eq!(
            typed("Z", KeyCode::KeyZ, None, control | shift),
            event(Event::Redo)
        );
        // A Russian keyboard copies with the same key.
        assert_eq!(typed("с", KeyCode::KeyC, None, control), event(Event::Copy));
        assert_eq!(typed("q", KeyCode::KeyQ, Some("\u{11}"), control), None);

        let select = Event::Caret {
            to: Move::WordLeft,
            select: true,
        };
        assert_eq!(
            named(NamedKey::ArrowLeft, true, control | shift),
            event(select)
        );
        assert_eq!(
            named(NamedKey::Delete, false, none),
            event(Event::Erase(Move::Right))
        );
        assert_eq!(named(NamedKey::Space, true, none), text(" "));
        assert_eq!(named(NamedKey::Enter, true, none), text("\n"));
        let end = Event::Caret {
            to: Move::End,
            select: false,
        };
        assert_eq!(named(NamedKey::End, false, control), event(end));
        assert_eq!(named(NamedKey::Tab, false, alt), None);
    }
}
