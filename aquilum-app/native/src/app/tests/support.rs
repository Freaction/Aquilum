use super::*;
use crate::render::Renderer;
use crate::ui::settings::Binding;
use masonry::app::VisualLayerPlan;
use masonry::core::{PointerScrollEvent, ScrollDelta, WidgetId};

pub(super) fn wait_until(tries: usize, millis: u64, mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..tries {
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(millis));
    }
    false
}

pub(super) fn scroll_offset(h: &Harness, id: WidgetId) -> f64 {
    h.root.get_widget(id).and_then(|w| w.downcast::<crate::ui::scroll::ScrollArea<masonry::widgets::Flex>>()).map(|w| w.inner().offset()).unwrap()
}

pub(super) fn note_offset(h: &Harness) -> f64 {
    scroll_offset(h, h.app.note_ids.as_ref().unwrap().scroll.id())
}

pub(super) fn caret(h: &Harness) -> usize {
    h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap().inner().caret_offset()
}

pub(super) fn bench_scale(default: f64) -> f64 {
    std::env::var("AQUILUM_BENCH_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

pub(super) fn raster_threads() -> u16 {
    std::env::var("AQUILUM_BENCH_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| crate::args::defaults().threads)
}

pub(super) fn channel(pixel: u32, shift: u32) -> i32 {
    ((pixel >> shift) & 0xff) as i32
}

pub(super) fn differing_pixels(a: &[u32], b: &[u32]) -> usize {
    a.iter().zip(b).filter(|&(&x, &y)| [0, 8, 16].iter().any(|&s| (channel(x, s) - channel(y, s)).abs() > 2)).count()
}

pub(super) fn render_full(layers: &VisualLayerPlan, width: u16, height: u16, scale: f64) -> Renderer {
    let mut full = Renderer::new(2);
    full.render(layers, width, height, scale, theme::background()).unwrap();
    full
}

pub(super) fn dump(name: &str, renderer: &Renderer) {
    if let Ok(out) = std::env::var("AQ_OUT") {
        std::fs::write(std::path::Path::new(&out).join(name), renderer.png()).unwrap();
    }
}

impl Harness {
    pub(super) fn watch_vault(&self) {
        let root = aquilum_core::search::paths::canonical_path(self.vault.path());
        self.app.workspace.core.watcher.watch(&root).expect("наблюдатель за базой запущен");
    }

    pub(super) fn write_note(&self, name: &str, text: &str) -> std::path::PathBuf {
        let path = self.vault.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    pub(super) fn frame(&mut self, width: u16, height: u16, scale: f64) -> Renderer {
        let (layers, _) = self.root.redraw();
        render_full(&layers, width, height, scale)
    }

    pub(super) fn snapshot(&mut self, name: &str) {
        if std::env::var_os("AQ_OUT").is_some() {
            let shot = self.frame(W as u16, H as u16, 1.0);
            dump(name, &shot);
        }
    }

    pub(super) fn step(&mut self) {
        self.app.on_core_events(&mut self.root);
        self.deliver();
    }

    pub(super) fn wait_for(&mut self, done: impl Fn(&Harness) -> bool) -> bool {
        wait_until(1500, 20, || {
            self.step();
            done(self)
        })
    }

    pub(super) fn scroll(&mut self, at: (f64, f64), scale: f64, delta: (f64, f64)) -> bool {
        let state = pointer_at(at.0, at.1, scale);
        self.root.handle_pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: MOUSE, delta: ScrollDelta::PixelDelta(PhysicalPosition::new(delta.0, delta.1)), state })).is_handled()
    }

    pub(super) fn pointer_move(&mut self, x: f64, y: f64) {
        self.root.handle_pointer_event(moved(MOUSE, pointer_at(x, y, 1.0)));
    }

    pub(super) fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> Outcome {
        self.drag_with(from, to, MOUSE)
    }

    pub(super) fn drag_with(&mut self, from: (f64, f64), to: (f64, f64), pointer: PointerInfo) -> Outcome {
        let state = |x: f64, y: f64, pressed: bool| {
            let mut state = pointer_at(x, y, 1.0);
            if pressed {
                state.buttons.insert(PointerButton::Primary);
            }
            state
        };
        self.root.handle_pointer_event(moved(pointer, state(from.0, from.1, false)));
        self.root.handle_pointer_event(PointerEvent::Down(PointerButtonEvent { pointer, ..primary(state(from.0, from.1, true)) }));
        for step in 1..=10 {
            let k = f64::from(step) / 10.0;
            self.root.handle_pointer_event(moved(pointer, state(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k, true)));
        }
        self.root.handle_pointer_event(PointerEvent::Up(PointerButtonEvent { pointer, ..primary(state(to.0, to.1, false)) }));
        self.deliver()
    }

    pub(super) fn replace_body(&mut self, text: &str) {
        let body = self.app.note_ids.as_ref().unwrap().body;
        let range = 0..self.app.text.byte_len() - self.app.hidden;
        body.edit(&mut self.root, |mut editor| crate::ui::editor::TextEditor::apply_external(&mut editor, range.clone(), text, true));
        self.act(body.id(), crate::ui::editor::TextAction::Edited(vec![crate::ui::editor::Edit { range, inserted: text.len(), head: true }]));
    }

    pub(super) fn save_now(&mut self) {
        for _ in 0..1000 {
            self.app.tick(&mut self.root, std::time::Instant::now() + std::time::Duration::from_secs(3600));
            if self.app.note.as_ref().is_none_or(|note| note.deadline().is_none()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub(super) fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            self.key(Key::Character(ch.to_string().into()), Modifiers::empty());
        }
    }

    pub(super) fn focus_editor(&mut self) -> WidgetId {
        let editor = self.app.editor_id().unwrap();
        self.root.handle_text_event(TextEvent::WindowFocusChange(true));
        self.root.focus_on(Some(editor));
        editor
    }

    pub(super) fn body_text(&self) -> String {
        let body = self.app.note_ids.as_ref().unwrap().body;
        body.get(&self.root).unwrap().inner().text()
    }

    pub(super) fn tab_paths(&self) -> Vec<Option<String>> {
        self.app
            .tabs
            .tabs()
            .iter()
            .map(|t| t.path().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()))
            .collect()
    }

    pub(super) fn binding(&self, what: &str, pick: impl Fn(&Binding) -> bool) -> WidgetId {
        match &self.app.popup {
            Some(Popup::Settings { dialog, .. }) => dialog.bindings.iter().find_map(|(id, b)| pick(b).then_some(*id)).unwrap_or_else(|| panic!("{what}")),
            _ => panic!("настройки не открыты"),
        }
    }

    pub(super) fn open_section(&mut self, section: Section) {
        let center = self.root.get_widget(self.nav(section)).unwrap().ctx().bounding_box().center();
        self.click(center.x, center.y);
    }

    pub(super) fn nav(&self, section: Section) -> WidgetId {
        match &self.app.popup {
            Some(Popup::Settings { dialog, .. }) => dialog.nav.iter().find(|tab| tab.section == section && tab.entry.is_none()).map(|tab| tab.id).unwrap(),
            _ => panic!("настройки не открыты"),
        }
    }

    pub(super) fn wait_cover(&mut self, wait: bool) {
        for _ in 0..500 {
            if self.app.refresh_covers(&mut self.root) || !wait {
                return;
            }
            let _ = self.root.redraw();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

pub(super) fn texts(widget: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>) -> Vec<String> {
    let own = widget.downcast::<crate::ui::widgets::Label>().map(|label| label.inner().text().to_owned());
    own.into_iter().chain(widget.children().into_iter().flat_map(texts)).collect()
}
