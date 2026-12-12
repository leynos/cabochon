//! Translate keyboard, text composition and pointer events to session inputs.
use cabochon_clerestory::{DeviceSize, ImeEvent, Input};
use winit::{
    event::{ElementState, Ime, MouseButton, WindowEvent},
    keyboard::{Key, ModifiersState, NamedKey, PhysicalKey},
};

use super::{float_boundary, window::Native};

/// Ignore minimized surfaces until the next non-empty resize.
pub(super) fn configure(size: winit::dpi::PhysicalSize<u32>, factor: f64) -> Option<Input> {
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let scale = float_boundary::scale(factor)?;
    Some(Input::Configure(
        DeviceSize {
            width: size.width,
            height: size.height,
        },
        scale,
    ))
}

/// Avoid interpreting IME commits as a second keyboard shortcut.
pub(super) fn composition(ime: Ime) -> Input {
    Input::Ime(match ime {
        Ime::Enabled => ImeEvent::Enabled,
        Ime::Disabled => ImeEvent::Disabled,
        Ime::Preedit(text, range) => ImeEvent::Preedit(text, range.map_or(0, |r| r.0)),
        Ime::Commit(text) => ImeEvent::Commit(text),
    })
}

/// Preserve the physical Latin-layout fallback for non-Latin shortcuts.
fn chord(key: &str, m: ModifiersState) -> String {
    let mut text = String::new();
    for (set, prefix) in [
        (m.control_key(), "Ctrl+"),
        (m.alt_key(), "Alt+"),
        (m.shift_key(), "Shift+"),
        (m.super_key(), "Meta+"),
    ] {
        if set {
            text.push_str(prefix);
        }
    }
    text.push_str(key);
    text
}

/// Named keys use Clerestory's portable spelling.
pub(super) fn keyboard(
    key: Key,
    physical: PhysicalKey,
    m: ModifiersState,
    editing: bool,
) -> Option<Input> {
    let plain =
        !m.intersects(ModifiersState::CONTROL | ModifiersState::ALT | ModifiersState::SUPER);
    let logical = match key {
        Key::Named(NamedKey::F10) if m.is_empty() => return Some(Input::Menu(0)),
        Key::Named(NamedKey::Space) if editing && plain => return Some(Input::Text(" ".into())),
        Key::Character(s) if editing && plain => return Some(Input::Text(s.to_string())),
        Key::Character(s) => s.to_string(),
        Key::Named(k) => format!("{k:?}").trim_start_matches("Arrow").to_owned(),
        _ => return None,
    };
    let latin = match physical {
        PhysicalKey::Code(code) => format!("{code:?}").strip_prefix("Key").map(|s| chord(s, m)),
        PhysicalKey::Unidentified(_) => None,
    };
    Some(Input::Key(chord(&logical, m), latin))
}

/// Forward only pressed keys and primary clicks to the session.
pub(super) fn translate(
    native: &mut Native,
    window_event: WindowEvent,
    editing: bool,
) -> Option<Input> {
    let config = || configure(native.window.inner_size(), native.window.scale_factor());
    match window_event {
        WindowEvent::CloseRequested => Some(Input::Close),
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => config(),
        WindowEvent::RedrawRequested if native.tree.is_none() => config(),
        WindowEvent::RedrawRequested => Some(Input::Redraw),
        WindowEvent::Focused(value) => Some(Input::Focused(value)),
        WindowEvent::Ime(ime) => Some(composition(ime)),
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } if event.state.is_pressed() => keyboard(
            event.logical_key,
            event.physical_key,
            native.modifiers,
            editing,
        ),
        WindowEvent::MouseInput {
            button: MouseButton::Left,
            state: ElementState::Pressed,
            ..
        } => native.click(),
        other => {
            track(native, &other);
            None
        }
    }
}

/// Remember transient input state without forcing a redraw.
fn track(native: &mut Native, event: &WindowEvent) {
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            native.pointer = float_boundary::pointer(position.x, position.y);
        }
        WindowEvent::CursorLeft { .. } => native.pointer = None,
        WindowEvent::ModifiersChanged(value) => native.modifiers = value.state(),
        _ => {}
    }
}
