use std::collections::BTreeMap;

const LANGUAGES: &str = "\
af Afrikaans;am አማርኛ;ar العربية;az Azərbaycan;ba Башҡортса;be Беларуская;bg Български;bn বাংলা;bo བོད་ཡིག;br Brezhoneg;bs Bosanski;\
ca Català;ckb کوردی;cs Čeština;cv Чӑвашла;cy Cymraeg;da Dansk;de Deutsch;dz རྫོང་ཁ;el Ελληνικά;en English;eo Esperanto;es Español;\
et Eesti;eu Euskara;fa فارسی;fi Suomi;fr Français;ga Gaeilge;gl Galego;gu ગુજરાતી;he עברית;hi हिन्दी;hr Hrvatski;hu Magyar;hy Հայերեն;\
id Indonesia;is Íslenska;it Italiano;ja 日本語;ka ქართული;kk Қазақша;km ខ្មែរ;kn ಕನ್ನಡ;ko 한국어;ky Кыргызча;la Latina;lo ລາວ;lt Lietuvių;\
lv Latviešu;mk Македонски;ml മലയാളം;mn Монгол;mr मराठी;ms Melayu;my မြန်မာ;nb Norsk bokmål;ne नेपाली;nl Nederlands;nn Norsk nynorsk;\
no Norsk;pa ਪੰਜਾਬੀ;pl Polski;ps پښتو;pt Português;ro Română;ru Русский;si සිංහල;sk Slovenčina;sl Slovenščina;sq Shqip;sr Српски;\
sv Svenska;sw Kiswahili;ta தமிழ்;te తెలుగు;tg Тоҷикӣ;th ไทย;tr Türkçe;tt Татарча;ug ئۇيغۇرچە;uk Українська;ur اردو;uz O‘zbek;\
vi Tiếng Việt;yi ייִדיש;zh 中文";

pub(super) fn base(language: &str) -> &str {
    language.split(['-', '_', '.']).next().unwrap_or_default()
}

pub(super) fn title(language: &str) -> Option<&'static str> {
    LANGUAGES.split(';').filter_map(|entry| entry.split_once(' ')).find(|(code, _)| code.eq_ignore_ascii_case(base(language))).map(|(_, title)| title)
}

pub(super) fn script(letter: char) -> u32 {
    match u32::from(letter) {
        0..=0x24f | 0x1e00..=0x1eff => 0,
        0xac00..=0xd7a3 => 0xac,
        code => code >> 8,
    }
}

pub(super) fn spaced(letter: char) -> bool {
    !matches!(u32::from(letter), 0xe00..=0x109f | 0x1780..=0x17ff | 0x2e80..=0x9fff | 0xf900..=0xfaff | 0x20000..)
}

fn letter(language: &str) -> Option<char> {
    title(language)?.chars().next()
}

pub(super) fn script_of(language: &str) -> u32 {
    if language.contains("Latn") {
        0
    } else if language.contains("Cyrl") {
        script('я')
    } else {
        letter(language).map_or(0, script)
    }
}

fn code(language: &str) -> String {
    language.replace('_', "-").to_lowercase()
}

pub(super) fn chosen(installed: Vec<String>, locales: &[String]) -> Vec<String> {
    let rank = |name: &str| {
        let code = code(name);
        let region = code.rsplit('-').next().unwrap_or_default();
        let better = [locales.iter().any(|locale| self::code(locale) == code), region == base(&code), region == "us"];
        better.iter().position(|better| *better).unwrap_or(better.len())
    };
    let mut best: BTreeMap<(String, u32), String> = BTreeMap::new();
    for name in installed.into_iter().filter(|name| letter(name).is_none_or(spaced)) {
        let language = (base(&name).to_lowercase(), script_of(&name));
        if best.get(&language).is_none_or(|other| rank(&name) < rank(other)) {
            best.insert(language, name);
        }
    }
    best.into_values().collect()
}

pub(super) fn usual(language: &str, locales: &[String]) -> bool {
    let known = base(language);
    known == "en" || locales.iter().any(|locale| base(locale) == known)
}
