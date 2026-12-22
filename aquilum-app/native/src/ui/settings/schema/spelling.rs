use super::*;
use crate::spelling::Listed;
use crate::system::DESKTOP;

const DICTIONARIES: &str = "https://extensions.libreoffice.org/?Tags%5B%5D=50";

fn label(key: &str) -> String {
    t(&format!("settings.spelling.{key}"))
}

fn dictionary((at, listed): (usize, &Listed)) -> Row {
    let (about, control) = match listed.uploaded() {
        false => {
            let about = if !listed.fetched { "system" } else if listed.missing().is_some() { "awaited" } else { "fetched" };
            (t_with(&format!("settings.spelling.{about}"), &[("name", &listed.name.replace('_', "-"))]), Control::Switch(listed.on))
        }
        true => {
            let remove = Button::new(t("common.delete"), Action::RemoveDictionary(listed.name.clone()));
            let more = Button::new(t("settings.sync.more"), Action::Menu(vec![remove])).icon(ButtonIcon::More);
            let origin = || t_with("settings.spelling.uploaded", &[("name", &listed.name)]);
            (listed.missing().map_or_else(origin, |part| t_with("settings.spelling.missing", &[("name", &listed.name), ("part", part)])), Control::Switched(listed.on, vec![more]))
        }
    };
    bound(listed.title(), Some(about), control, Setter::Dictionary(at))
}

pub(super) fn spelling(config: &AppConfig, ctx: &Context) -> Vec<Block> {
    let (listed, failed) = &ctx.dictionaries;
    let vault = ctx.workspace.is_some();
    let find = Button::new(label("find"), Action::OpenUrl(DICTIONARIES.to_owned()));
    let add = Button::new(label("add"), Action::PickDictionary).enabled(vault);
    let more = info(label("own"), Some(failed.clone().unwrap_or_else(|| label(if DESKTOP { "ownHint" } else { "ownHintPhone" }))), Control::Buttons(vec![find, add]));
    let none = listed.is_empty().then(|| info(label("none"), Some(label("noneHint")), Control::Buttons(Vec::new())));
    let dictionaries = none.into_iter().chain(listed.iter().enumerate().map(dictionary)).chain([Row { alert: failed.is_some(), ..more }]);
    let check = row(label("check"), Some(label("checkHint")), Control::Switch(config.spelling.check), |c, v| c.spelling.check = flag(v));
    let area = Control::Area { name: "words", value: ctx.words.join(", "), height: ctx.heights.get("words").copied() };
    let words = vault.then(|| bound(label("words"), Some(label("wordsHint")), area, Setter::Words));
    vec![
        Block { title: label("title"), rows: std::iter::once(check).chain(words).collect() },
        Block { title: label("dictionaries"), rows: dictionaries.collect() },
    ]
}
