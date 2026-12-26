//! Exercise native input mapping without constructing an event loop.

#![cfg(test)]

use cabochon_clerestory::ImeEvent;
use pretty_assertions::assert_eq;
use rstest::rstest;
use winit::{
    event::Ime,
    keyboard::{Key, KeyCode, ModifiersState as Mods, NamedKey, PhysicalKey},
};

use super::{
    Input,
    float_boundary::{pointer, scale},
    input::{composition, keyboard},
};

#[rstest]
#[case(Key::Character("й".into()),Mods::CONTROL,true,Input::Key("Ctrl+й".into(),Some("Ctrl+Q".into())))]
#[case(Key::Character("й".into()),Mods::empty(),true,Input::Text("й".into()))]
#[case(Key::Named(NamedKey::F10), Mods::empty(), false, Input::Menu(0))]
#[case(Key::Named(NamedKey::Space),Mods::empty(),true,Input::Text(" ".into()))]
#[case(Key::Named(NamedKey::ArrowRight),Mods::empty(),false,Input::Key("Right".into(),Some("Q".into())))]
fn native_keys(
    #[case] key: Key,
    #[case] mods: Mods,
    #[case] editing: bool,
    #[case] expected: Input,
) {
    assert_eq!(
        keyboard(key, PhysicalKey::Code(KeyCode::KeyQ), mods, editing),
        Some(expected),
        "incorrect session event"
    );
}

#[rstest]
#[case(Ime::Enabled, ImeEvent::Enabled)]
#[case(Ime::Disabled, ImeEvent::Disabled)]
#[case(Ime::Commit("你".into()),ImeEvent::Commit("你".into()))]
#[case(Ime::Preedit("ni".into(),Some((2,2))),ImeEvent::Preedit("ni".into(),2))]
fn native_ime(#[case] ime: Ime, #[case] expected: ImeEvent) {
    assert_eq!(
        composition(ime),
        Input::Ime(expected),
        "composition changed"
    );
}

#[rstest]
fn physical_positions() {
    assert_eq!(
        scale(1.25).map(cabochon_lapidary::Scale120::steps),
        Some(150),
        "fractional scale"
    );
    assert_eq!(scale(f64::NAN), None, "invalid scale accepted");
    assert_eq!(
        pointer(-0.5, 3.1).map(cabochon_lapidary::DevicePoint::pixel),
        Some((-1, 3)),
        "incorrect pixel containing pointer"
    );
    assert_eq!(pointer(f64::INFINITY, 0.0), None, "infinite position");
}

#[rstest]
fn physical_key_with_no_layout() {
    let unknown = PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified);
    assert_eq!(
        keyboard(Key::Dead(None), unknown, Mods::empty(), true),
        None,
        "dead key committed early"
    );
    assert_eq!(
        keyboard(Key::Named(NamedKey::Tab), unknown, Mods::SHIFT, false),
        Some(Input::Key("Shift+Tab".into(), None)),
        "missing logical fallback"
    );
}

#[rstest]
fn replay_boundary() {
    assert!(
        crate::Mode::Replay(vec![Input::Close; 256]).check().is_ok(),
        "rejected bounded replay"
    );
    assert!(
        crate::Mode::Replay(vec![Input::Close; 257])
            .check()
            .is_err(),
        "accepted overlong replay"
    );
}

#[rstest]
#[case(0, 300)]
#[case(300, 0)]
fn minimized(#[case] width: u32, #[case] height: u32) {
    let size = winit::dpi::PhysicalSize::new(width, height);
    assert_eq!(
        super::input::configure(size, 1.0),
        None,
        "allocated minimized viewport"
    );
}
