use jni::jni_str;

use super::engines::{Answer, Checker};
use super::trust::{trusted, witnessed};
use crate::android::java;

struct System {
    language: String,
    proven: bool,
}

fn answer(fixes: &str) -> Answer {
    if fixes.is_empty() { Answer::Known } else { Answer::Wrong(fixes.split('\t').filter(|fix| !fix.is_empty()).map(str::to_owned).collect()) }
}

impl Checker for System {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        let asked = witnessed(&self.language, words).join("\n");
        let Some(reply) = java::ask_texts(jni_str!("spell"), [&self.language, &asked]) else { return Vec::new() };
        trusted(&mut self.proven, words.len(), reply.split('\n').map(answer).collect()).unwrap_or_else(|| {
            java::send_text(jni_str!("spellLater"), &self.language);
            Vec::new()
        })
    }
}

impl Drop for System {
    fn drop(&mut self) {
        java::send_text(jni_str!("spellClose"), &self.language);
    }
}

pub(super) fn languages() -> Vec<String> {
    java::read_text(jni_str!("spellLanguages")).unwrap_or_default().lines().map(str::to_owned).collect()
}

pub(super) fn open(language: &str) -> Option<Box<dyn Checker>> {
    java::ask_text(jni_str!("spellOpen"), language).map(|language| Box::new(System { language, proven: false }) as Box<dyn Checker>)
}
