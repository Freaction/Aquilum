use super::*;
use crate::app::dictation::Control;
use crate::dictation::{Phase, Source};
use aquilum_core::speech::Update;

fn heard(h: &mut Harness, phase: Phase, updates: Vec<(Option<Source>, Update)>) {
    h.app.dictation.hear(phase, updates);
    h.app.on_dictation(&mut h.root);
}

fn draft(source: Option<Source>, text: &str) -> (Option<Source>, Update) {
    (source, Update::Draft(text.to_owned()))
}

fn press(h: &mut Harness, which: Control) {
    let id = h.app.spoken.control(which).unwrap_or_else(|| panic!("нет кнопки {which:?}"));
    let widget = h.root.get_widget(id).unwrap();
    let center = widget.ctx().window_transform().transform_rect_bbox(widget.ctx().border_box()).center();
    h.click(center.x, center.y);
}

fn running(h: &Harness) -> bool {
    h.app.spoken.control(Control::Pause).is_some()
}

#[test]
fn stop_and_pause_act_at_once_keep_the_visible_draft_and_ignore_what_comes_later() {
    if !aquilum_core::speech::supported() { return; }
    for (button, paused) in [(Control::Toggle, false), (Control::Pause, true)] {
        let mut h = Harness::new();
        let note = h.vault.path().join("a.md");
        super::dictation_away::start(&mut h, note);
        heard(&mut h, Phase::Listening, vec![draft(None, "сказано до нажатия")]);
        press(&mut h, button);
        assert!(!running(&h), "{button:?}: плашка не сменилась сразу");
        assert_eq!(h.app.spoken.control(Control::Resume).is_some(), paused, "{button:?}: кнопка продолжить");
        assert!(h.body_text().ends_with(" сказано до нажатия"), "{button:?}: черновик пропал: {:?}", h.body_text());
        heard(&mut h, Phase::Listening, vec![(None, Update::Final("поздняя фраза".to_owned())), draft(None, "поздний черновик")]);
        assert!(!h.body_text().contains("поздн"), "{button:?}: после нажатия дописано: {:?}", h.body_text());
        assert!(!running(&h), "{button:?}: поток вернул плашку записи");
    }
}

#[test]
fn cancel_while_the_models_load_brings_back_the_start_button_at_once() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = Harness::new();
    let note = h.vault.path().join("a.md");
    super::dictation_away::start(&mut h, note);
    heard(&mut h, Phase::Loading, Vec::new());
    let before = h.body_text();
    press(&mut h, Control::Toggle);
    heard(&mut h, Phase::Listening, vec![draft(None, "загрузилось")]);
    assert!(!running(&h), "отмена загрузки не сработала сразу");
    assert_eq!(h.body_text(), before, "текст изменился без черновика");
}

#[test]
fn drafts_of_both_sources_heard_in_a_background_note_stay_on_stop() {
    if !aquilum_core::speech::supported() || Source::chosen("both").len() < 2 { return; }
    let mut h = Harness::new();
    let mut config = h.config();
    config.dictation.source = "both".to_owned();
    h.app.workspace.core.settings.update_config(config).unwrap();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    super::dictation_away::start(&mut h, a.clone());
    h.open(b);
    heard(&mut h, Phase::Listening, vec![draft(Some(Source::Microphone), "голос"), draft(Some(Source::System), "звук")]);
    press(&mut h, Control::Toggle);
    h.app.persist();
    let text = std::fs::read_to_string(&a).unwrap();
    for (source, said) in [(Source::Microphone, "голос"), (Source::System, "звук")] {
        assert!(text.contains(&format!("**{}:** {said}", source.label())), "{source:?} потерян: {text:?}");
    }
    assert_eq!(h.body_text(), "другая");
}
