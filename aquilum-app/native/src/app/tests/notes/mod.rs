use super::*;

mod book_file;
mod cover;
mod document_card;
mod cover_narrow;
mod cover_render;
mod find;
mod grips;
mod menu;
mod menu_embeds;
mod page;
mod place;
mod saving;
mod slash;
mod spelling;
mod dictionaries;
mod suggest;
mod taken;
mod title;
mod reading_undo;
mod vector;
mod videos;

fn editing(text: &str, moves: &[NamedKey]) -> Harness {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", text);
    h.app.tree.decorate(&mut h.root, crate::ui::file_tree::Decor::Properties, std::slice::from_ref(&note), true.then_some(crate::ui::file_tree::ON));
    h.open(note);
    let _ = h.root.redraw();
    h.focus_editor();
    for key in moves {
        h.key(Key::Named(key.clone()), Modifiers::empty());
    }
    h
}

fn compose(h: &mut Harness, word: &str) {
    h.root.handle_text_event(TextEvent::Ime(masonry::core::Ime::Preedit(word.into(), Some((word.len(), word.len())))));
}

fn tap_suggestion(h: &mut Harness, index: usize) {
    let (layer, view) = h.app.suggest_layer.clone().expect("подсказки не открылись");
    h.root.edit_widget(view.editor, |mut w| crate::ui::editor::TextEditor::commit_compose(&mut w.downcast()));
    h.act(layer, crate::ui::menu::MenuChoice::Item(index));
}
