use super::*;
use crate::ui::editor::TextAction;
use crate::ui::settings::Binding;
use crate::ui::settings::schema::{Action, Setter};
use crate::ui::widgets::Pressed;
use aquilum_core::sync::{Cloud, Problem, SyncStatus};

fn field(h: &Harness, at: usize) -> masonry::core::WidgetId {
    h.binding("поле формы входа", |binding| matches!(binding, Binding::Text { setter: Setter::SignIn(found), .. } if *found == at))
}

fn typed(h: &Harness, at: usize) -> String {
    h.root.get_widget(field(h, at)).unwrap().downcast::<crate::ui::editor::TextEditor>().unwrap().inner().text()
}

#[test]
fn a_password_cloud_is_entered_through_the_form_and_a_refused_entry_keeps_what_was_typed() {
    let mut h = Harness::new();
    h.app.open_settings(&mut h.root);
    h.open_section(Section::Sync);
    let connect = h.binding("кнопка подключения WebDAV", |binding| matches!(binding, Binding::Button(Action::SyncConnect(Cloud::Webdav, _))));
    h.send(connect, Pressed);
    assert_eq!(h.root.focused_widget(), Some(field(&h, 0)), "после нажатия можно сразу набирать адрес");
    let _ = h.root.redraw();
    let frame = |id| h.root.get_widget(id).unwrap().ctx().bounding_box();
    let view = frame(match &h.app.popup { Some(Popup::Settings { dialog, .. }) => dialog.content.id(), _ => unreachable!() });
    let last = frame(h.binding("кнопка входа", |binding| matches!(binding, Binding::Button(Action::SyncSignIn))));
    assert!(view.y0 <= frame(field(&h, 0)).y0 && last.y1 <= view.y1, "форма последнего облака раскрылась за краем окна: {last:?} в {view:?}");

    for (at, text) in ["ftp://сервер", "логин", "пароль"].into_iter().enumerate() {
        h.send(field(&h, at), TextAction::Changed(text.to_owned()));
    }
    h.app.refresh_settings(&mut h.root);
    assert_eq!([typed(&h, 0), typed(&h, 1), typed(&h, 2)], ["ftp://сервер", "логин", "пароль"], "перестроение раздела не стирает набранное");

    let enter = h.binding("кнопка входа", |binding| matches!(binding, Binding::Button(Action::SyncSignIn)));
    h.send(enter, Pressed);
    let status = |h: &Harness| h.app.workspace.core.sync.get(Cloud::Webdav).status();
    assert!(h.wait_for(|h| matches!(status(h), SyncStatus::Off(Some(Problem::Refused(reason))) if reason.contains("адрес сервера"))), "отказ виден причиной: {:?}", status(&h));
    assert_eq!([typed(&h, 0), typed(&h, 2)], ["ftp://сервер", "пароль"], "после отказа форма на месте с прежним вводом");

    let cancel = h.binding("кнопка отмены входа", |binding| matches!(binding, Binding::Button(Action::SyncDisconnect(Cloud::Webdav))));
    h.send(cancel, Pressed);
    assert!(h.app.sign_in.is_none());
    h.binding("после отмены снова одна кнопка", |binding| matches!(binding, Binding::Button(Action::SyncConnect(Cloud::Webdav, _))));
}

#[test]
fn the_password_stays_hidden_until_the_eye_inside_its_field_is_pressed() {
    use crate::ui::editor::TextEditor;
    use crate::ui::tokens::size;
    let mut h = Harness::new();
    h.app.open_settings(&mut h.root);
    h.open_section(Section::Sync);
    let connect = h.binding("кнопка подключения Облака Mail", |binding| matches!(binding, Binding::Button(Action::SyncConnect(Cloud::Mail, _))));
    h.send(connect, Pressed);
    let _ = h.root.redraw();
    let masked = |h: &Harness, at: usize| h.root.get_widget(field(h, at)).unwrap().downcast::<TextEditor>().unwrap().inner().masked();
    assert!(!masked(&h, 1) && masked(&h, 2), "скрыт только пароль");

    h.root.focus_on(Some(field(&h, 2)));
    h.type_text("тайна");
    h.deliver();
    assert_eq!(h.app.sign_in.as_ref().map(|draft| draft.fields[2].as_str()), Some("тайна"), "набранное под точками доходит до формы");
    let frame = h.root.get_widget(field(&h, 2)).unwrap().ctx().bounding_box();
    let side = crate::ui::widgets::ControlSize::S.fit().field_content();
    let eye = masonry::kurbo::Point::new(frame.x1 + size::INPUT_GAP + side / 2.0, frame.center().y);
    let mut shot = |x: f64, y: f64| {
        h.pointer_move(x, y);
        h.frame(W as u16, H as u16, 1.0).frame_pixels().to_vec()
    };
    let (idle, hovered) = (shot(10.0, 300.0), shot(eye.x, eye.y));
    let edge = eye.y as usize * W as usize + (eye.x - side / 2.0 + 1.0) as usize;
    assert_eq!(idle[edge], hovered[edge], "наведение не красит фон под глазиком");
    assert!(differing_pixels(&idle, &hovered) > 0, "наведение подсвечивает сам значок");
    for shown in [true, false] {
        h.click(eye.x, eye.y);
        assert_eq!(masked(&h, 2), !shown, "глазик внутри поля переключает показ пароля");
        assert_eq!(h.root.focused_widget(), Some(field(&h, 2)), "после глазика можно печатать дальше");
        assert_eq!(typed(&h, 2), "тайна", "переключение не трогает сам пароль");
    }
    h.app.refresh_settings(&mut h.root);
    assert!(masked(&h, 2) && typed(&h, 2) == "тайна", "после перестроения раздела пароль снова скрыт и не потерян");
}
