use super::*;
use crate::ui::editor::TextEditor;
use winit::window::{ImeHint, ImeRequest, ImeRequestData};
#[cfg(not(target_os = "android"))]
use winit::window::{ImeCapabilities, ImeEnableRequest, ImePurpose, ImeSurroundingText};

fn focused_editor(root: &RenderRoot) -> Option<&TextEditor> {
    Some(root.get_widget(root.focused_widget()?)?.downcast::<TextEditor>()?.inner())
}

#[cfg(not(target_os = "android"))]
fn surrounding(editor: Option<&TextEditor>) -> ImeSurroundingText {
    let (_, text, cursor, anchor) = editor.map(|editor| editor.surrounding(None)).unwrap_or_default();
    ImeSurroundingText::new(text, cursor, anchor).expect("выдержка редактора короче 4000 байт и на границах символов")
}

#[cfg(target_os = "android")]
fn ime_state(editor: &TextEditor, base: Option<usize>) -> (usize, crate::ime_sync::AppState) {
    let (base, text, cursor, anchor) = editor.surrounding(base);
    (base, crate::ime_sync::AppState { text, anchor, cursor, preedit: editor.composing() })
}

fn hint(editor: Option<&TextEditor>) -> ImeHint {
    if editor.is_some_and(TextEditor::multiline) {
        ImeHint::MULTILINE | ImeHint::AUTO_CAPITALIZATION | ImeHint::SPELLCHECK | ImeHint::COMPLETION
    } else if editor.is_some_and(TextEditor::masked) {
        ImeHint::empty()
    } else {
        ImeHint::COMPLETION
    }
}

impl Host {
    #[cfg(not(target_os = "android"))]
    pub(super) fn ime_start(&mut self, window: &dyn Window) {
        if self.ime_enabled {
            return;
        }
        let editor = self.root.as_ref().and_then(focused_editor);
        let text = surrounding(editor);
        let data = ImeRequestData::default()
            .with_cursor_area(Position::Logical((0.0, 0.0).into()), Size::Logical((1.0, 1.0).into()))
            .with_hint_and_purpose(hint(editor), if editor.is_some_and(TextEditor::masked) { ImePurpose::Password } else { ImePurpose::Normal })
            .with_surrounding_text(text.clone());
        let capabilities = ImeCapabilities::new().with_cursor_area().with_hint_and_purpose().with_surrounding_text();
        let request = ImeEnableRequest::new(capabilities, data).expect("запрос IME: возможности и данные согласованы");
        self.ime_enabled = window.request_ime_update(ImeRequest::Enable(request)).is_ok();
        self.ime_text = self.ime_enabled.then_some(text);
    }

    #[cfg(target_os = "android")]
    pub(super) fn ime_start(&mut self, _window: &dyn Window) {
        if !self.ime_enabled {
            let editor = self.root.as_ref().and_then(focused_editor);
            let (base, app) = editor.map(|editor| ime_state(editor, None)).unwrap_or_default();
            crate::android::ime::start(hint(editor).contains(ImeHint::MULTILINE), base, app);
            if editor.is_some_and(|editor| !editor.multiline()) {
                crate::android::ime::show();
            }
            self.ime_enabled = true;
        }
    }

    pub(super) fn ime_end(&mut self, window: &dyn Window) {
        #[cfg(target_os = "android")]
        crate::android::ime::stop();
        #[cfg(not(target_os = "android"))]
        let _ = window.request_ime_update(ImeRequest::Disable);
        #[cfg(target_os = "android")]
        let _ = window;
        self.ime_enabled = false;
        self.ime_area = None;
        self.ime_text = None;
    }

    pub(super) fn ime_moved(&mut self, window: &dyn Window, position: LogicalPosition<f64>, size: LogicalSize<f64>) {
        if !self.ime_enabled || self.ime_area == Some((position, size)) {
            return;
        }
        self.ime_area = Some((position, size));
        let k = self.app.scale();
        let position = LogicalPosition::new(position.x * k, position.y * k);
        let size = LogicalSize::new(size.width * k, size.height * k);
        let _ = window.request_ime_update(ImeRequest::Update(ImeRequestData::default().with_cursor_area(Position::Logical(position), Size::Logical(size))));
    }

    #[cfg(not(target_os = "android"))]
    pub(super) fn sync_ime_text(&mut self, window: &dyn Window) {
        if !self.ime_enabled {
            return;
        }
        let text = surrounding(self.root.as_ref().and_then(focused_editor));
        if self.ime_text.as_ref() == Some(&text) {
            return;
        }
        let _ = window.request_ime_update(ImeRequest::Update(ImeRequestData::default().with_surrounding_text(text.clone())));
        self.ime_text = Some(text);
    }

    #[cfg(target_os = "android")]
    pub(super) fn sync_ime_text(&mut self, _window: &dyn Window) {
        let Some(editor) = self.root.as_ref().and_then(focused_editor).filter(|_| self.ime_enabled) else { return };
        let (base, app) = ime_state(editor, crate::android::ime::base());
        crate::android::ime::report(base, app);
    }

    pub(super) fn finish_word(&mut self) {
        let Some(root) = &mut self.root else { return };
        if let Some(id) = root.focused_widget().filter(|&id| root.get_widget(id).is_some_and(|w| w.downcast::<TextEditor>().is_some())) {
            root.edit_widget(id, |mut widget| TextEditor::commit_compose(&mut widget.downcast::<TextEditor>()));
        }
    }

    #[cfg(target_os = "android")]
    pub(super) fn show_keyboard(&mut self) {
        let Some(window) = self.window.clone() else { return };
        if self.root.as_ref().and_then(focused_editor).is_some() {
            self.ime_start(&*window);
            crate::android::ime::show();
        }
    }

    #[cfg(target_os = "android")]
    pub(super) fn ime_inbox(&mut self) {
        use crate::ime_sync::Edit;
        let Some(root) = &mut self.root else { return };
        while crate::android::ime::waiting() {
            let (base, app) = focused_editor(root).map(|editor| ime_state(editor, crate::android::ime::base())).unwrap_or_default();
            for edit in crate::android::ime::take(base, &app) {
                match edit {
                    Edit::Ime(ime) => _ = root.handle_text_event(TextEvent::Ime(ime)),
                    Edit::Enter => {
                        for state in [KeyState::Down, KeyState::Up] {
                            let key = Key::Named(NamedKey::Enter);
                            let event = KeyboardEvent { state, key, code: Code::Enter, location: Location::Standard, modifiers: Modifiers::empty(), repeat: false, is_composing: false };
                            root.handle_text_event(TextEvent::Keyboard(event));
                        }
                    }
                    Edit::Select { anchor, cursor } => {
                        if let Some(id) = root.focused_widget() {
                            root.edit_widget(id, |mut widget| TextEditor::ime_select(&mut widget.downcast::<TextEditor>(), anchor, cursor));
                        }
                    }
                }
            }
        }
        for command in crate::android::ime::commands() {
            if let Some(editor) = root.focused_widget().filter(|_| focused_editor(root).is_some()) {
                self.app.text_command(root, editor, command);
            }
        }
        let images = crate::android::ime::images();
        self.app.drop_files(root, &images, None);
        for image in images {
            let _ = std::fs::remove_file(image);
        }
        if crate::android::ime::words() {
            self.app.recheck_words();
        }
        if crate::android::ime::sharing() {
            self.app.sharing(root, true);
        }
        for (title, text, files) in crate::android::ime::shares() {
            self.app.receive_shared(root, title, text, files);
        }
        for dictate in crate::android::ime::quick_notes() {
            self.app.quick_note(root, dictate);
        }
        if self.app.take_keyboard() {
            self.show_keyboard();
        }
    }
}
