use super::engines::Answer;
use super::languages::title;

const LENGTH: usize = 12;

pub(super) fn witnessed(language: &str, words: &[&str]) -> Vec<String> {
    let longest = words.iter().max_by_key(|word| word.chars().count()).copied().unwrap_or_default();
    let nonsense = longest.chars().rev().chain(longest.chars()).cycle().take(LENGTH).collect();
    words.iter().copied().chain(title(language)).map(str::to_owned).chain([nonsense]).collect()
}

pub(super) fn trusted(proven: &mut bool, count: usize, mut answers: Vec<Answer>) -> Option<Vec<Answer>> {
    let wary = matches!(answers.pop(), Some(Answer::Wrong(_)));
    *proven |= wary && answers.contains(&Answer::Known);
    answers.truncate(count);
    (wary && *proven).then_some(answers)
}
