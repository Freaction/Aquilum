use objc2::rc::autoreleasepool;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{NSRange, NSString};

use super::engines::{Answer, Checker};

struct System(String);

impl Checker for System {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        autoreleasepool(|_| {
            let (checker, language) = (NSSpellChecker::sharedSpellChecker(), NSString::from_str(&self.0));
            let wrong = |word: &&str| unsafe { checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(&NSString::from_str(word), 0, Some(&language), false, 0, std::ptr::null_mut()) };
            words.iter().map(|word| (wrong(word).length == 0).into()).collect()
        })
    }

    fn fixes(&mut self, word: &str) -> Vec<String> {
        autoreleasepool(|_| {
            let (word, language) = (NSString::from_str(word), NSString::from_str(&self.0));
            let range = NSRange::new(0, word.length());
            let fixes = NSSpellChecker::sharedSpellChecker().guessesForWordRange_inString_language_inSpellDocumentWithTag(range, &word, Some(&language), 0);
            fixes.map(|fixes| fixes.iter().map(|fix| fix.to_string()).collect()).unwrap_or_default()
        })
    }
}

pub(super) fn languages() -> Vec<String> {
    autoreleasepool(|_| NSSpellChecker::sharedSpellChecker().userPreferredLanguages().iter().map(|language| language.to_string()).collect())
}

pub(super) fn open(language: &str) -> Option<Box<dyn Checker>> {
    Some(Box::new(System(language.to_owned())))
}
