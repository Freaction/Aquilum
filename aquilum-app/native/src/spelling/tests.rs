use super::engines::{Answer, Checker};
use super::languages::{chosen, script, script_of, usual};
use super::*;

fn found(text: &str) -> Vec<String> {
    words(text).map(|(range, plain)| {
        assert!(!text[range].contains(' '), "слово захватило пробел: {text}");
        plain
    }).collect()
}

impl Spelling {
    pub fn busy(&self) -> bool {
        lock(&self.verdicts).running || self.changed.load(Ordering::Acquire)
    }

    pub fn hold(&self) -> impl Drop + '_ {
        lock(&self.sources)
    }

    pub(super) fn guesses(self: &Arc<Self>, word: &str) -> Vec<String> {
        let mut found = self.fixes(word);
        while found.is_empty() {
            found = self.fixes(word);
        }
        found
    }

    pub(super) fn knows(&self, word: &str) -> bool {
        self.ask(|sources| judged(sources, &[word])) == [Answer::Known]
    }
}

#[test]
fn only_plain_words_are_checked() {
    let cases: &[(&str, &[&str])] = &[
        ("", &[]),
        ("Привет, мир!", &["Привет", "мир"]),
        ("«кавычки» (скобки) [ещё]", &["кавычки", "скобки", "ещё"]),
        ("кто-то по-русски", &["кто-то", "по-русски"]),
        ("слово - тире -- и -- минус-", &["слово", "тире", "минус"]),
        ("don't can’t", &["don't", "can't"]),
        ("'в кавычках'", &["кавычках"]),
        ("за́мок и пере\u{ad}нос", &["замок", "перенос"]),
        ("e\u{301}te\u{301}", &[]),
        ("НДС США ООО", &[]),
        ("iPhone camelCase snake_case", &[]),
        ("Иванов-Петров", &["Иванов-Петров"]),
        ("я и ты", &["ты"]),
        ("h2o 5кг 2026 v1", &[]),
        ("https://example.com/path?a=b", &[]),
        ("почта me@mail.ru тут", &["почта", "тут"]),
        ("файл readme.md рядом", &["файл", "рядом"]),
        ("C:\\Users\\name и src/main.rs", &[]),
        ("и/или", &[]),
        ("конец.", &["конец"]),
        ("**жирный** *курсив*", &["жирный", "курсив"]),
        ("**при**вет", &[]),
        ("строка<br>другая <details>", &[]),
        ("~~зачёркнуто~~ ==маркер==", &["зачёркнуто", "маркер"]),
        ("...многоточие...", &["многоточие"]),
        ("日本語 テスト ภาษาไทย 漢字 한국어", &["한국어"]),
        ("हिन्दी में। १२३", &["हिन्दी", "में"]),
        ("می\u{200c}خواهم", &["می\u{200c}خواهم"]),
        ("---", &[]),
        ("\u{301}", &[]),
    ];
    for (text, expected) in cases {
        assert_eq!(found(text), *expected, "{text}");
    }
    let text = "ой, приввет!";
    assert_eq!(words(text).map(|(range, _)| &text[range]).collect::<Vec<_>>(), ["ой", "приввет"]);
}

#[test]
fn a_language_is_known_by_its_script() {
    for (language, letter) in [("ru-RU", 'ж'), ("uk", 'ї'), ("en_US", 'w'), ("de-DE", 'ß'), ("vi", 'ộ'), ("el_GR", 'ω'), ("he-IL", 'ש'), ("ar", 'ب'), ("fa-IR", 'پ'), ("hi", 'क'), ("pl", 'ł'), ("kk-KZ", 'қ'), ("sr-Cyrl-RS", 'ђ'), ("sr-Latn-RS", 'đ'), ("uz-Cyrl-UZ", 'ў')] {
        assert_eq!(script_of(language), script(letter), "{language}");
    }
    assert_eq!(["가", "한", "힣"].map(|text| script(text.chars().next().unwrap())), [script_of("ko-KR"); 3]);
}

struct Fake(&'static [&'static str]);

impl Checker for Fake {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        words.iter().map(|word| self.0.contains(word).into()).collect()
    }

    fn fixes(&mut self, _: &str) -> Vec<String> {
        self.0.iter().map(|word| (*word).to_owned()).collect()
    }
}

#[test]
fn a_word_is_wrong_only_for_a_dictionary_of_its_script() {
    let source = |language: &str, words| Source { name: language.into(), files: None, judges: vec![script_of(language)], checker: Some(Box::new(Fake(words))) };
    let mut sources = vec![source("ru", &["мир"]), source("uk", &["світ"])];
    for (word, known) in [("мир", true), ("світ", true), ("мирр", false), ("hello", true), ("日本", true)] {
        assert_eq!(judged(&mut sources, &[word]), [known.into()], "{word}");
    }
    assert_eq!(judged(&mut [], &["мирр"]), [Answer::Known], "без словарей всё верно");
}

struct Phone(Vec<Answer>);

impl Checker for Phone {
    fn answers(&mut self, _: &[&str]) -> Vec<Answer> {
        self.0.clone()
    }
}

#[test]
fn fixes_given_with_the_answer_are_kept_and_foreign_ones_are_dropped() {
    let offered = |fixes: &[&str]| Answer::Wrong(fixes.iter().map(|&fix| fix.to_owned()).collect());
    let source = |answers| Source { name: "ru".into(), files: None, judges: vec![script_of("ru")], checker: Some(Box::new(Phone(answers))) };
    let phone = || vec![offered(&["проверка", "driver's", "проверка"]), Answer::Known];
    assert_eq!(judged(&mut [source(phone())], &["прверка", "мир"]), [offered(&["проверка"]), Answer::Known]);
    assert_eq!(judged(&mut [source(phone()), source(vec![offered(&["поверка", "проверка"])])], &["прверка", "мир"]), [offered(&["проверка", "поверка"]), Answer::Known], "замены двух словарей складываются");
    assert_eq!(judged(&mut [source(vec![offered(&["а"])]), source(Vec::new())], &["прверка"]), [Answer::Unsure], "неготовый словарь ещё может узнать слово");
    assert_eq!(judged(&mut [source(Vec::new()), source(vec![Answer::Known])], &["мир"]), [Answer::Known]);
}

#[test]
fn a_service_is_believed_only_when_it_tells_words_from_nonsense() {
    let asked = trust::witnessed("ru-RU", &["мир", "прверка"]);
    assert_eq!(asked[..3], ["мир", "прверка", "Русский"]);
    assert_eq!((asked.len(), asked[3].chars().count()), (4, 12), "последним идёт бессмысленное слово");
    let wrong = || Answer::Wrong(Vec::new());
    let mut proven = false;
    let mut ask = |answers: [Answer; 4]| trust::trusted(&mut proven, 2, answers.into());
    assert_eq!(ask([Answer::Known, Answer::Known, Answer::Known, Answer::Known]), None, "служба ещё не проснулась и считает верным всё");
    assert_eq!(ask([wrong(), wrong(), wrong(), wrong()]), None, "русские слова проверяет английская модель");
    assert_eq!(ask([wrong(), wrong(), Answer::Known, wrong()]), Some(vec![wrong(), wrong()]), "заметка из одних ошибок");
    assert_eq!(ask([wrong(), wrong(), wrong(), wrong()]), Some(vec![wrong(), wrong()]), "язык уже доказан");
    assert_eq!(ask([Answer::Known, Answer::Known, Answer::Known, Answer::Known]), None, "службу выгрузили посреди работы");
}

#[test]
fn every_platform_lists_a_language_once() {
    let cases: &[(&str, &[&str], &[&str], &[&str])] = &[
        ("Windows", &["en-CA", "en-LR", "en-PH", "en-US", "ru-MO", "ru-RU"], &["en-US"], &["en-US", "ru-RU"]),
        ("Windows в Британии", &["en-GB", "en-US", "de-AT", "de-DE"], &["en-GB"], &["de-DE", "en-GB"]),
        ("macOS", &["en", "en_GB", "ru", "pt_BR", "pt_PT"], &["ru-RU", "pt-BR"], &["en", "pt_BR", "ru"]),
        ("Android", &["ru-RU", "en-US", "ru", "en"], &["ru-RU"], &["en", "ru-RU"]),
        ("Linux", &["en_AU", "en_US", "de_AT", "de_DE_frami", "sr", "sr-Latn", "uk_UA"], &["uk-UA", "C"], &["de_AT", "en_US", "sr-Latn", "sr", "uk_UA"]),
        ("пусто", &[], &["ru-RU"], &[]),
        ("неизвестный язык", &["xx-YY"], &[], &["xx-YY"]),
        ("письмо без пробелов", &["ja-JP", "zh-Hans-CN", "th", "ko", "ka"], &["ja-JP"], &["ka", "ko"]),
    ];
    for (platform, installed, locales, expected) in cases {
        let own = |list: &[&str]| list.iter().map(|&one| one.to_owned()).collect::<Vec<_>>();
        assert_eq!(chosen(own(installed), &own(locales)), *expected, "{platform}");
    }
    let system = |name: &str| Listed { name: name.into(), files: None, on: true };
    assert_eq!(["ru-RU", "ru_RU", "ru"].map(|name| (system(name).title(), system(name).id())), std::array::from_fn(|_| ("Русский".into(), "system/ru".into())), "выключатель не зависит от написания");
    assert_eq!((system("xx-YY").title(), system("xx-YY").missing()), ("xx-YY".into(), None));
    let locales = ["ru-RU".to_owned()];
    assert_eq!(["ru_RU", "en_GB", "bg_BG"].map(|name| usual(name, &locales)), [true, true, false], "из десятка словарей Linux сразу включены свои языки и английский");
}

#[cfg(windows)]
#[test]
fn the_windows_checker_answers_for_every_language_it_lists() {
    let languages = chosen(platform::languages(), &[]);
    for language in &languages {
        let mut checker = platform::open(language).unwrap_or_else(|| panic!("{language} не открыт"));
        let (right, wrong) = match languages::base(language) {
            "ru" => ("привет", "приввет"),
            "en" => ("hello", "helllo"),
            _ => continue,
        };
        assert_eq!(checker.answers(&[right, wrong]), [true.into(), false.into()], "{language}: {right}, {wrong}");
        assert!(checker.fixes(wrong).iter().any(|fix| fix == right), "{language}: {wrong}");
    }
}
