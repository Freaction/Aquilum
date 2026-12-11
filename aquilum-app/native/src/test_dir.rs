pub fn tempdir() -> tempfile::TempDir {
    let root = aquilum_core::search::paths::canonical_path(&std::env::temp_dir());
    tempfile::Builder::new().tempdir_in(root).expect("временный каталог")
}

pub fn command() -> masonry::core::keyboard::Modifiers {
    if cfg!(target_os = "macos") { masonry::core::keyboard::Modifiers::META } else { masonry::core::keyboard::Modifiers::CONTROL }
}

pub fn word_modifier() -> masonry::core::keyboard::Modifiers {
    if cfg!(target_os = "macos") { masonry::core::keyboard::Modifiers::ALT } else { masonry::core::keyboard::Modifiers::CONTROL }
}

pub(crate) use crate::host::{PRIMARY_MOUSE as MOUSE, TOUCH};

pub fn options(width: u32, height: u32, scale_factor: f64) -> masonry::app::RenderRootOptions {
    masonry::app::RenderRootOptions {
        default_properties: std::sync::Arc::new(masonry::core::DefaultProperties::new()),
        use_system_fonts: true,
        size_policy: masonry::app::WindowSizePolicy::User,
        size: masonry::dpi::PhysicalSize::new(width, height),
        scale_factor,
        test_font: None,
    }
}

pub fn key(root: &mut masonry::app::RenderRoot, key: masonry::core::keyboard::Key, modifiers: masonry::core::keyboard::Modifiers) {
    key_with_code(root, key, masonry::core::keyboard::Code::Unidentified, modifiers);
}

pub fn key_with_code(root: &mut masonry::app::RenderRoot, key: masonry::core::keyboard::Key, code: masonry::core::keyboard::Code, modifiers: masonry::core::keyboard::Modifiers) {
    use masonry::core::keyboard::{KeyState, KeyboardEvent, Location};
    let key = crate::ui::keymap::shortcut_key(key, code, modifiers);
    for state in [KeyState::Down, KeyState::Up] {
        let event = KeyboardEvent { state, key: key.clone(), code, location: Location::Standard, modifiers, repeat: false, is_composing: false };
        root.handle_text_event(masonry::core::TextEvent::Keyboard(event));
    }
}

pub fn pointer_at(x: f64, y: f64, scale_factor: f64) -> masonry::core::PointerState {
    masonry::core::PointerState { position: masonry::dpi::PhysicalPosition::new(x, y), count: 1, scale_factor, ..Default::default() }
}

pub fn moved(pointer: masonry::core::PointerInfo, current: masonry::core::PointerState) -> masonry::core::PointerEvent {
    masonry::core::PointerEvent::Move(masonry::core::PointerUpdate { pointer, current, coalesced: vec![], predicted: vec![] })
}

pub fn primary(state: masonry::core::PointerState) -> masonry::core::PointerButtonEvent {
    masonry::core::PointerButtonEvent { pointer: MOUSE, button: Some(masonry::core::PointerButton::Primary), state }
}

pub type Signals = std::rc::Rc<std::cell::RefCell<Vec<masonry::app::RenderRootSignal>>>;

pub fn watched(widget: masonry::core::NewWidget<dyn masonry::core::Widget>, width: u32, height: u32) -> (masonry::app::RenderRoot, Signals) {
    let signals: Signals = std::rc::Rc::default();
    let sink = std::rc::Rc::clone(&signals);
    let mut root = masonry::app::RenderRoot::new(widget, move |signal| sink.borrow_mut().push(signal), options(width, height, 1.0));
    crate::ui::theme::register_fonts(&mut root);
    let _ = root.redraw();
    (root, signals)
}

pub fn tip_frame(root: &mut masonry::app::RenderRoot, signals: &Signals) -> (Option<(String, masonry::core::WidgetId)>, bool) {
    use masonry::app::RenderRootSignal;
    crate::ui::timer::fire(root, std::time::Instant::now());
    root.handle_window_event(masonry::core::WindowEvent::AnimFrame(std::time::Duration::from_millis(16)));
    let (mut shown, mut removed) = (None, false);
    let taken = std::mem::take(&mut *signals.borrow_mut());
    for signal in taken {
        match signal {
            RenderRootSignal::NewLayer(masonry::core::LayerType::Tooltip(text), widget, at) => {
                shown = Some((text, widget.id()));
                root.add_layer(widget, at);
            }
            RenderRootSignal::RemoveLayer(id) => {
                root.remove_layer(id);
                removed = true;
            }
            _ => {}
        }
    }
    let _ = root.redraw();
    (shown, removed)
}
