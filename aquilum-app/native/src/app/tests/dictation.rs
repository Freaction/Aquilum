use super::*;
use crate::ui::settings::schema::Section;

fn placed(widget: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>) -> masonry::kurbo::Rect {
    widget.ctx().window_transform().transform_rect_bbox(widget.ctx().border_box())
}

fn bounds(h: &Harness, id: masonry::core::WidgetId) -> masonry::kurbo::Rect {
    placed(h.root.get_widget(id).unwrap())
}

fn capsule(h: &Harness) -> masonry::kurbo::Rect {
    let slot = h.root.get_widget(h.app.chrome.as_ref().unwrap().dictation.id()).unwrap();
    placed(slot.children()[0].children()[0])
}

fn control(h: &Harness, which: crate::app::dictation::Control) -> masonry::kurbo::Rect {
    bounds(h, h.app.spoken.control(which).unwrap_or_else(|| panic!("{which:?}")))
}

#[test]
fn the_dictation_capsule_floats_in_the_bottom_right_corner_and_setup_opens_model_settings() {
    use crate::app::dictation::Control;
    if !aquilum_core::speech::supported() { return; }
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    h.settle();
    let canvas = bounds(&h, h.app.note_ids.as_ref().unwrap().scroll.id());
    let pill = capsule(&h);
    assert!((canvas.x1 - pill.x1 - crate::ui::tokens::size::DICTATION_INSET).abs() <= 1.0, "капсула стоит у правого края: {pill:?} in {canvas:?}");
    assert!((canvas.y1 - pill.y1 - crate::ui::tokens::size::DICTATION_INSET).abs() <= 1.0, "{pill:?} in {canvas:?}");
    assert_eq!(pill.height(), crate::ui::dictation::METRICS.idle);
    let sources = control(&h, Control::Sources);
    assert!((sources.x1 - pill.x1).abs() <= 1.0, "стрелка источника справа в капсуле");
    h.click(sources.center().x, sources.center().y);
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("source menu") };
    let pick = commands.iter().position(|item| *item == crate::app::MenuCommand::DictationSource("both")).unwrap();
    h.act(*layer, crate::ui::menu::MenuChoice::Item(pick));
    assert_eq!(h.config().dictation.source, "both");
    let start = control(&h, Control::Toggle);
    h.click(start.center().x, start.center().y);
    assert!(matches!(&h.app.popup, Some(Popup::Settings { dialog, .. }) if dialog.section == Section::Dictation));
}

#[test]
fn the_running_capsule_has_its_buttons_under_the_pointer_and_lets_clicks_through_beside_it() {
    use crate::app::dictation::Control;
    let mut h = Harness::new();
    let note = h.vault.path().join("a.md");
    super::dictation_away::start(&mut h, note);
    h.settle();
    let pill = capsule(&h);
    assert_eq!(pill.height(), crate::ui::dictation::METRICS.height);
    for which in [Control::Pause, Control::Toggle] {
        let id = h.app.spoken.control(which).unwrap();
        let center = bounds(&h, id).center();
        assert!(pill.contains(center), "{which:?} внутри капсулы");
        assert_eq!(h.root.get_layer_root(0).find_widget_under_pointer(center).map(|w| w.id()), Some(id), "{which:?} под указателем");
    }
    let body = h.app.note_ids.as_ref().unwrap().body.id();
    h.root.focus_on(None);
    h.click(pill.x0 - 24.0, pill.center().y);
    assert_eq!(h.root.focused_widget(), Some(body), "клик рядом с капсулой попадает в текст");
    h.app.dictation.hear(crate::dictation::Phase::Paused, Vec::new());
    h.app.on_dictation(&mut h.root);
    assert!(h.app.spoken.control(Control::Resume).is_some() && h.app.spoken.control(Control::Pause).is_none(), "на паузе кнопка «Продолжить»");
}

#[test]
fn a_lost_microphone_shows_a_chip_and_the_other_note_chip_opens_the_dictated_note() {
    use crate::app::dictation::Control;
    use crate::dictation::{Level, Source};
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    super::dictation_away::start(&mut h, a.clone());
    h.app.dictation.level(vec![Level { source: Source::Microphone, value: 0, lost: true, devices: Vec::new() }]);
    h.app.on_dictation(&mut h.root);
    let slot = h.root.get_widget(h.app.chrome.as_ref().unwrap().dictation.id()).unwrap();
    let chips = slot.children()[0].children()[0].children().into_iter().filter(|child| child.downcast::<crate::ui::dictation::Chip>().is_some()).count();
    assert_eq!(chips, 1, "плашка «Нет микрофона»");
    h.open(b);
    h.settle();
    let open = control(&h, Control::Open);
    assert!(capsule(&h).contains(open.center()));
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|note| note.is(&a)), "плашка открывает заметку, в которую идёт диктовка");
}

#[test]
fn the_running_capsule_floats_over_the_graph_and_the_reader_and_leads_back_to_its_note() {
    use crate::app::dictation::Control;
    let mut h = Harness::new();
    let note = h.write_note("a.md", "текст");
    super::dictation_away::start(&mut h, note.clone());
    h.app.open_graph(&mut h.root);
    h.settle();
    assert!(h.app.spoken.control(Control::Toggle).is_some(), "на графе видна капсула со стопом");
    let open = control(&h, Control::Open);
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|shown| shown.is(&note)), "с графа плашка ведёт в заметку");
    let file = h.vault.path().join("книга.fb2");
    std::fs::write(&file, crate::reader::tests::sample_fb2()).unwrap();
    h.app.open_reader(&mut h.root, crate::app::reader::Opening { file, page: None, quote: None });
    h.settle();
    let book = bounds(&h, h.app.reader.as_ref().expect("читалка не открылась").view.id());
    assert!(book.contains(capsule(&h).center()), "капсула лежит поверх книги");
    let open = control(&h, Control::Open);
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|shown| shown.is(&note)), "из читалки плашка ведёт в заметку");
    h.app.dictation.hear(crate::dictation::Phase::Off, Vec::new());
    h.app.on_dictation(&mut h.root);
    h.app.open_graph(&mut h.root);
    assert!(h.app.spoken.control(Control::Toggle).is_none(), "без записи на графе капсулы нет");
}

#[test]
fn refreshing_dictation_settings_keeps_an_open_microphone_menu_valid() {
    use crate::ui::settings::{Binding, controls::Changed};
    let mut h = Harness::new();
    h.app.show_settings(&mut h.root, Section::Dictation);
    h.settle();
    let button = h.binding("microphone", |binding| matches!(binding, Binding::Dropdown { .. }));
    h.act(button, Changed::OpenMenu(masonry::kurbo::Rect::new(500.0, 200.0, 700.0, 240.0)));
    let Some(Popup::Settings { menu: Some(menu), .. }) = &h.app.popup else { panic!("menu not open") };
    let layer = menu.layer;
    h.app.refresh_section(&mut h.root, Section::Dictation);
    assert!(h.root.has_widget(button), "refresh removed the open menu's button");
    h.act(layer, crate::ui::menu::MenuChoice::Item(0));
    assert!(matches!(h.app.popup, Some(Popup::Settings { menu: None, .. })));
}

#[test]
fn quick_dictation_without_a_model_offers_the_download_instead_of_an_empty_note() {
    let mut h = Harness::new();
    let a = h.vault.path().join("a.md");
    h.open(a.clone());
    h.quick_note(true);
    assert!(h.app.note.as_ref().is_some_and(|note| note.is(&a)));
    assert!(!h.vault.path().join("Без названия.md").exists(), "пустая заметка создана без модели");
    if aquilum_core::speech::supported() {
        assert!(matches!(&h.app.popup, Some(Popup::Settings { dialog, .. }) if dialog.section == Section::Dictation));
    }
}
