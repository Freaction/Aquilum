use super::*;

impl Harness {
    pub(in crate::app::tests) fn type_search(&mut self, text: &str) {
        let field = match &self.app.popup {
            Some(Popup::Search(state)) => state.field_id(),
            _ => panic!("поиск не открыт"),
        };
        self.send(field, crate::ui::editor::TextAction::Changed(text.into()));
    }

    pub(in crate::app::tests) fn wait_indexed(&mut self, documents: u64) {
        let vault = self.vault.path().to_string_lossy().into_owned();
        self.app.start_index();
        wait_until(250, 20, || {
            let status = self.app.workspace.core.search.status(Some(&vault));
            status.state == aquilum_core::search::models::SearchIndexState::Ready && !status.updating && status.indexed_documents >= documents
        });
    }

    pub(in crate::app::tests) fn wait_results(&mut self, at_least: usize) -> usize {
        let count = |h: &Harness| match &h.app.popup {
            Some(Popup::Search(state)) => state.result_count(),
            _ => 0,
        };
        let found = wait_until(250, 20, || {
            self.app.on_core_events(&mut self.root);
            count(self) >= at_least
        });
        assert!(found, "поиск не дал результатов");
        count(self)
    }
}

#[test]
fn search_finds_opens_and_creates_notes() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    h.write_note("Кофе.md", "Заметка про обжарку кофе");
    h.write_note("Чай.md", "Кофе тоже упомянут");
    h.wait_indexed(3);
    h.app.open_search(&mut h.root);
    h.type_search("кофе");
    assert_eq!(h.wait_results(2), 2);
    h.app.search_key(&mut h.root, &Key::Named(NamedKey::ArrowDown), Modifiers::empty());
    let second = match &h.app.popup {
        Some(Popup::Search(state)) => state.selected_path(),
        _ => unreachable!(),
    };
    h.app.search_key(&mut h.root, &Key::Named(NamedKey::Enter), Modifiers::empty());
    assert!(h.app.popup.is_none());
    assert_eq!(h.app.tabs.active().path(), Some(second.as_path()));

    h.app.open_search(&mut h.root);
    h.type_search("Новая идея");
    h.app.search_key(&mut h.root, &Key::Named(NamedKey::Enter), Modifiers::SHIFT);
    assert!(vault.join("Новая идея.md").exists());
    assert_eq!(h.app.tabs.active().path(), Some(vault.join("Новая идея.md").as_path()));
}

#[test]
fn an_unsaved_edit_is_found_as_soon_as_the_search_opens() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_string_lossy().into_owned();
    let note = h.write_note("Дневник.md", "Начало дня");
    h.app.start_index();
    wait_until(250, 20, || {
        let status = h.app.workspace.core.search.status(Some(&vault));
        status.state == aquilum_core::search::models::SearchIndexState::Ready && !status.updating && status.indexed_documents >= 1
    });
    h.app.open(&mut h.root, note);
    h.parked();
    let body = h.app.note_ids.as_ref().unwrap().body;
    h.root.focus_on(Some(body.id()));
    let end = body.get(&h.root).map_or(0, |b| b.inner().len());
    body.edit(&mut h.root, |mut b| crate::ui::editor::TextEditor::select_byte_range(&mut b, end, end));
    h.type_text(" щукаплывёт");

    h.app.open_search(&mut h.root);
    h.type_search("щукаплывёт");
    assert_eq!(h.wait_results(1), 1, "правка ищется сразу, без ожидания автосохранения");
}

#[test]
fn a_word_still_being_composed_already_searches() {
    let mut h = Harness::new();
    h.write_note("Кофе.md", "Заметка про обжарку кофе");
    h.wait_indexed(2);
    h.app.open_search(&mut h.root);
    let field = match &h.app.popup {
        Some(Popup::Search(state)) => state.field_id(),
        _ => panic!("поиск не открыт"),
    };
    h.root.focus_on(Some(field));
    h.root.handle_text_event(masonry::core::TextEvent::Ime(masonry::core::Ime::Preedit("кофе".into(), Some((8, 8)))));
    h.deliver();
    assert_eq!(h.wait_results(1), 1);
}

#[test]
fn the_cross_clears_the_query_and_then_closes_the_search() {
    let mut h = Harness::new();
    h.app.open_search(&mut h.root);
    h.type_search("кофе");
    for open in [true, false] {
        let Some(Popup::Search(state)) = &h.app.popup else { panic!("поиск закрылся раньше времени") };
        h.send(state.clear_id(), crate::ui::widgets::Pressed);
        assert_eq!(h.app.popup.is_some(), open);
    }
}

#[test]
fn a_narrow_or_low_window_gives_the_search_all_its_room_and_the_keyboard_only_covers_its_end() {
    let mut h = Harness::new();
    h.app.open_search(&mut h.root);
    let layer = h.app.lookup_layer().unwrap();
    let card = |h: &mut Harness, (width, height): (f64, f64), (top, bottom): (f64, f64)| {
        h.root.handle_window_event(masonry::core::WindowEvent::Resize(PhysicalSize::new(width as u32, height as u32)));
        h.app.fit_window(&mut h.root, Size::new(width, height), masonry::kurbo::Insets::new(0.0, top, 0.0, bottom));
        h.settle();
        let layers = h.root.get_widget(layer).unwrap().children();
        let shown = layers[0].ctx();
        (shown.bounding_box().y0, shown.bounding_box().y0 + shown.content_box().height())
    };
    for (window, insets, expected) in [
        ((1400.0, 1000.0), (0.0, 0.0), (150.0, 850.0)),
        ((1400.0, 800.0), (0.0, 0.0), (120.0, 680.0)),
        ((1400.0, 600.0), (0.0, 0.0), (20.0, 580.0)),
        ((1400.0, 560.0), (0.0, 0.0), (8.0, 552.0)),
        ((1400.0, 559.0), (0.0, 0.0), (0.0, 559.0)),
        ((600.0, 1000.0), (0.0, 0.0), (150.0, 850.0)),
        ((599.0, 1000.0), (0.0, 0.0), (0.0, 1000.0)),
        ((800.0, 1200.0), (24.0, 400.0), (132.0, 692.0)),
        ((412.0, 915.0), (24.0, 0.0), (24.0, 915.0)),
        ((412.0, 915.0), (24.0, 336.0), (24.0, 579.0)),
        ((883.0, 412.0), (24.0, 0.0), (24.0, 412.0)),
        ((883.0, 412.0), (24.0, 200.0), (24.0, 212.0)),
        ((883.0, 200.0), (24.0, 176.0), (24.0, 24.0)),
    ] {
        let shown = card(&mut h, window, insets);
        assert_eq!(shown, expected, "окно {window:?}, поля {insets:?}");
    }
}
