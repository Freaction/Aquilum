use aquilum_core::text::cancel::Cancel;
use crop::RopeSlice;
use masonry::app::RenderRoot;

use super::super::book::Picked;
use super::super::{App, jobs};
use crate::i18n::plural;
use crate::ui::widgets::Facts;

fn count(text: RopeSlice<'_>, cancel: &Cancel) -> Option<(u64, u64)> {
    let (mut words, mut characters) = (0, 0);
    crate::rope::each_line(text, |line| {
        if !crate::ui::editor::is_meta(line) {
            words += line.split_whitespace().filter(|word| word.contains(char::is_alphanumeric)).count() as u64;
            characters += line.chars().count() as u64;
        }
        !cancel.is_cancelled()
    });
    (!cancel.is_cancelled()).then_some((words, characters))
}

impl App {
    pub(in crate::app) fn refresh_stats(&self, root: &mut RenderRoot) {
        let cancel = self.stats_scan.next();
        if !self.on_note_page(root) || !self.workspace.core.settings.get_config().ui.note_stats {
            return self.show_stats(root, String::new());
        }
        let (text, hidden) = (self.text.clone(), self.hidden);
        jobs::deliver("фон: счёт слов", self.picked_tx.clone(), &self.workspace.wake, move || {
            let (words, characters) = count(text.byte_slice(hidden..), &cancel)?;
            Some(Picked::Stats([plural("editor.words", words), plural("editor.characters", characters)].join(Facts::GAP), cancel))
        });
    }

    pub(in crate::app) fn show_stats(&self, root: &mut RenderRoot, text: String) {
        if let Some(chrome) = &self.chrome {
            chrome.facts.edit(root, |mut facts| Facts::set(&mut facts, text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted(text: &str) -> (u64, u64) {
        count(crop::Rope::from(text).byte_slice(..), &Cancel::never()).unwrap()
    }

    #[test]
    fn words_are_what_a_reader_would_count_and_characters_leave_out_line_breaks() {
        for (text, words, characters) in [
            ("", 0, 0),
            ("\n\n\n", 0, 0),
            ("слово", 1, 5),
            ("два слова\n", 2, 9),
            ("  отступ  ", 1, 10),
            ("раз — два", 2, 9),
            ("кто-то пришёл, 2026 год", 4, 23),
            ("# Заголовок", 1, 11),
            ("- [ ] дело\n- раз\n---\n> цитата", 3, 26),
            ("**жирный** и `код`", 3, 18),
            ("| a | b |\n| --- | --- |\n| 1 | 2 |\n<!--q-table:{\"cols\":[90,90]}-->", 4, 31),
            ("смайл 🙂 тут", 2, 11),
            ("неразрывный\u{a0}пробел", 2, 18),
        ] {
            assert_eq!(counted(text), (words, characters), "{text:?}");
        }
    }

    #[test]
    fn a_long_note_is_counted_whole_and_a_newer_count_stops_the_older() {
        let text = "Обычная строка заметки, в ней семь слов ровно.\n".repeat(20_000);
        assert_eq!(counted(&text), (8 * 20_000, 46 * 20_000));
        let scan = aquilum_core::text::cancel::Generation::default();
        let old = scan.next();
        scan.next();
        assert_eq!(count(crop::Rope::from(text).byte_slice(..), &old), None);
    }
}
