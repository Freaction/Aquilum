use super::{qualified, requalify, retarget, Change};
use crate::search::wiki::parser::{extract, WikiLink};
use std::path::{Path, PathBuf};

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

fn applied(text: &str, change: impl Fn(&WikiLink) -> Option<Change>) -> String {
    let mut out = text.to_owned();
    for (range, new) in extract(text).iter().filter_map(change).rev() {
        out.replace_range(range, &new);
    }
    out
}

const BASES: &[&str] = &["/b/Личная", "/b/Работа", "/x/Офис/Дело", "/y/Дело"];

fn moved(source: &str, text: &str, target: &str) -> String {
    let bases = paths(BASES);
    applied(text, |link| retarget(&bases, Path::new(source), text, link, Path::new(target)))
}

#[test]
fn a_link_into_another_base_follows_the_renamed_note_and_keeps_its_prefix_anchor_and_label() {
    let from = "/b/Личная/Заметка.md";
    let renamed = "/b/Работа/Итоги.md";
    assert_eq!(moved(from, "см. [[Работа:Отчёт]] и всё", renamed), "см. [[Работа:Итоги]] и всё");
    assert_eq!(moved(from, "[[работа : Отчёт#Раздел|подпись]]", renamed), "[[работа : Итоги#Раздел|подпись]]");
    assert_eq!(moved(from, "[[Работа:Отчёт.md]]", renamed), "[[Работа:Итоги]]");
    assert_eq!(moved(from, "![[Работа:Отчёт]]", renamed), "![[Работа:Итоги]]");
    assert_eq!(moved(from, r"| [[Работа:Отчёт\|подпись]] |", renamed), r"| [[Работа:Итоги\|подпись]] |");
    assert_eq!(moved(from, "[[Работа:  Отчёт ]]", renamed), "[[Работа:  Итоги ]]");
    assert_eq!(moved(from, "[[Работа:Папка/Отчёт]]", "/b/Работа/Новая/Отчёт.md"), "[[Работа:Новая/Отчёт]]");
    assert_eq!(moved(from, r"[[Работа:Папка\Отчёт]]", "/b/Работа/Папка/Итоги.md"), "[[Работа:Папка/Итоги]]");
    assert_eq!(moved(from, "[[Офис/Дело:Отчёт]]", "/x/Офис/Дело/Итоги.md"), "[[Офис/Дело:Итоги]]");
}

#[test]
fn naming_its_own_base_survives_a_rename_and_a_plain_link_stays_plain() {
    let from = "/b/Работа/Заметка.md";
    let renamed = "/b/Работа/Итоги.md";
    assert_eq!(moved(from, "[[Работа:Отчёт]]", renamed), "[[Работа:Итоги]]");
    assert_eq!(moved(from, "[[Отчёт#Раздел]]", renamed), "[[Итоги#Раздел]]");
}

#[test]
fn a_note_carried_into_another_base_is_reached_by_the_shortest_unique_name() {
    assert_eq!(moved("/b/Работа/Заметка.md", "[[Отчёт]]", "/b/Личная/Отчёт.md"), "[[Личная:Отчёт]]");
    assert_eq!(moved("/b/Личная/Заметка.md", "[[Работа:Отчёт|подпись]]", "/b/Личная/Отчёт.md"), "[[Отчёт|подпись]]");
    assert_eq!(moved("/b/Личная/Заметка.md", "[[Работа:Отчёт]]", "/x/Офис/Дело/Отчёт.md"), "[[Офис/Дело:Отчёт]]");
    assert_eq!(moved("/b/Работа/Заметка.md", "[[Папка/Отчёт]]", "/y/Дело/Папка/Отчёт.md"), "[[y/Дело:Папка/Отчёт]]");
}

#[test]
fn nothing_changes_when_the_link_already_points_right_or_cannot_point_anywhere() {
    for (source, text, target) in [
        ("/b/Личная/Заметка.md", "[[Работа:Итоги]]", "/b/Работа/Итоги.md"),
        ("/b/Личная/Заметка.md", "[[Работа:Итоги]]", "/b/Работа/Архив/Итоги.md"),
        ("/b/Личная/Заметка.md", "[[Работа:#Раздел]]", "/b/Работа/Итоги.md"),
        ("/b/Личная/Заметка.md", "`[[Работа:Отчёт]]`", "/b/Работа/Итоги.md"),
        ("/b/Личная/Заметка.md", "```\n[[Работа:Отчёт]]\n```", "/b/Работа/Итоги.md"),
        ("/b/Личная/Заметка.md", "[[Работа:Отчёт]]", "/вне баз/Итоги.md"),
        ("/b/Личная/Заметка.md", "без ссылок", "/b/Работа/Итоги.md"),
    ] {
        assert_eq!(moved(source, text, target), text, "{text} → {target}");
    }
}

fn base_renamed(before: &[&str], after: &[&str], text: &str) -> String {
    let (before, after) = (paths(before), paths(after));
    applied(text, |link| requalify(&before, &after, link))
}

#[test]
fn renaming_a_base_renames_it_in_every_link_and_keeps_the_rest_of_the_link() {
    let (before, after) = (["/b/Личная", "/b/Работа"], ["/b/Личная", "/b/Проекты"]);
    let text = "[[Работа:Отчёт]], [[работа:Отчёт#Р|п]], [[ Работа :Отчёт]], ![[Работа:Схема]], [[Работа:]], [[Личная:Отчёт]], [[Отчёт]], [[Нет:Отчёт]]";
    assert_eq!(
        base_renamed(&before, &after, text),
        "[[Проекты:Отчёт]], [[Проекты:Отчёт#Р|п]], [[ Проекты :Отчёт]], ![[Проекты:Схема]], [[Проекты:]], [[Личная:Отчёт]], [[Отчёт]], [[Нет:Отчёт]]"
    );
    assert_eq!(base_renamed(&before, &["/b/Личная", "/b/работа"], "[[Работа:Отчёт]]"), "[[Работа:Отчёт]]", "смена регистра не трогает ссылки");
}

#[test]
fn a_rename_that_makes_twins_qualifies_both_and_one_that_parts_them_keeps_what_still_works() {
    let text = "[[Дело:А]] [[Личная:Б]] [[Офис/Дело:В]]";
    assert_eq!(base_renamed(&["/b/Личная", "/x/Офис/Дело"], &["/b/Дело", "/x/Офис/Дело"], text), "[[Офис/Дело:А]] [[b/Дело:Б]] [[Офис/Дело:В]]");
    let twins = ["/x/Офис/Дело", "/y/Дело"];
    assert_eq!(
        base_renamed(&twins, &["/x/Офис/Дело", "/y/Архив"], "[[y/Дело:А]] [[Офис/Дело:Б]] [[Дело:В]]"),
        "[[Архив:А]] [[Офис/Дело:Б]] [[Дело:В]]",
        "неоднозначная ссылка не угадывается"
    );
}

#[test]
fn renaming_a_parent_folder_moves_the_bases_inside_it() {
    assert_eq!(base_renamed(&["/x/Офис/Дело", "/y/Дело"], &["/x/Контора/Дело", "/y/Дело"], "[[Офис/Дело:А]] [[y/Дело:Б]]"), "[[Контора/Дело:А]] [[y/Дело:Б]]");
    assert_eq!(
        base_renamed(&["/b/Работа", "/b/Работа/Архив"], &["/b/Дело", "/b/Дело/Архив"], "[[Архив:А]] [[Работа/Архив:Б]] [[Работа:В]]"),
        "[[Архив:А]] [[Архив:Б]] [[Дело:В]]"
    );
}

#[test]
fn a_place_in_another_base_is_named_by_that_base() {
    let bases = paths(BASES);
    let home = Path::new("/b/Работа");
    let named = |path: &str| qualified(&bases, home, Path::new(path), |base| crate::search::paths::relative_slash_path(base, Path::new(path)));
    assert_eq!(named("/b/Работа/Папка/Отчёт.md"), "Папка/Отчёт.md");
    assert_eq!(named("/b/Личная/Отчёт.md"), "Личная:Отчёт.md");
    assert_eq!(named("/y/Дело/Отчёт.md"), "y/Дело:Отчёт.md");
}
