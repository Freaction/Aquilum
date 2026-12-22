use windows::Win32::Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree, IEnumString};
use windows::core::{HSTRING, PWSTR, Result};

use super::engines::{Answer, Checker};

struct System(ISpellChecker);

unsafe impl Send for System {}

fn strings(list: &IEnumString) -> Vec<String> {
    std::iter::from_fn(|| {
        let mut next = [PWSTR::null()];
        let _ = unsafe { list.Next(&mut next, None) };
        let text = (!next[0].is_null()).then(|| unsafe { String::from_utf16_lossy(next[0].as_wide()) });
        unsafe { CoTaskMemFree(Some(next[0].0 as _)) };
        text
    })
    .collect()
}

impl Checker for System {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        let known = |word: &&str| {
            let Ok(errors) = (unsafe { self.0.Check(&HSTRING::from(*word)) }) else { return true };
            let mut error = None;
            let _ = unsafe { errors.Next(&mut error) };
            error.is_none()
        };
        words.iter().map(|word| known(word).into()).collect()
    }

    fn fixes(&mut self, word: &str) -> Vec<String> {
        unsafe { self.0.Suggest(&HSTRING::from(word)) }.map(|list| strings(&list)).unwrap_or_default()
    }
}

fn factory() -> Result<ISpellCheckerFactory> {
    unsafe {
        CoIncrementMTAUsage()?;
        CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)
    }
}

pub(super) fn languages() -> Vec<String> {
    let supported = factory().and_then(|factory| unsafe { factory.SupportedLanguages() });
    supported.map_err(|error| report!("языки проверки Windows не получены: {error}")).map(|list| strings(&list)).unwrap_or_default()
}

pub(super) fn open(language: &str) -> Option<Box<dyn Checker>> {
    let checker = factory().and_then(|factory| unsafe { factory.CreateSpellChecker(&HSTRING::from(language)) });
    checker.map_err(|error| report!("проверка {language} не открыта: {error}")).ok().map(|checker| Box::new(System(checker)) as Box<dyn Checker>)
}
