use super::engines::Checker;
use crate::android::java;

pub(super) fn languages() -> Vec<String> {
    java::read_text(jni::jni_str!("languages")).unwrap_or_default().lines().map(str::to_owned).collect()
}

pub(super) fn open(_: &str) -> Option<Box<dyn Checker>> {
    None
}
