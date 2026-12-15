use super::*;
use aquilum_core::sync::{Deletions, Problem};

const BRIEF: usize = 40;

fn brief(text: &str) -> String {
    match text.char_indices().nth(BRIEF) {
        Some((cut, _)) => format!("{}…", text[..cut].trim_end()),
        None => text.to_owned(),
    }
}

fn capital(text: String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

fn problem(problem: &Problem) -> String {
    let said = |key: &str, error: &str| t_with(&format!("settings.sync.problems.{key}"), &[("error", &brief(error))]);
    match problem {
        Problem::Login => t("settings.sync.problems.login"),
        Problem::Taken => t("settings.sync.problems.taken"),
        Problem::Changed => t("settings.sync.problems.changed"),
        Problem::Gone => t("settings.sync.problems.gone"),
        Problem::Refused(error) => said("refused", error),
        Problem::Device(error) => said("device", error),
    }
}

pub(super) fn trouble(status: &SyncStatus) -> Option<String> {
    Some(match status {
        SyncStatus::Off(Some(Problem::Login)) => t("settings.sync.badLogin"),
        SyncStatus::Off(Some(other)) => t_with("settings.sync.signInFailed", &[("problem", &problem(other))]),
        SyncStatus::Failed(other) => capital(problem(other)),
        SyncStatus::Unsynced { files, problem: other, .. } => {
            t_with("settings.sync.unsynced", &[("problem", &capital(problem(other))), ("files", &plural("settings.trash.files", *files as u64))])
        }
        SyncStatus::Full(space) => match space.free {
            Some(free) => t_with("settings.sync.full", &[("missing", &format_size(space.needed.saturating_sub(free)))]),
            None => t("settings.sync.fullUnknown"),
        },
        _ => return None,
    })
}

pub(super) fn side(planned: usize, here: usize) -> &'static str {
    match here {
        0 => "Cloud",
        _ if here == planned => "Here",
        _ => "Both",
    }
}

pub(super) fn choice(state: &CloudState) -> Vec<Row> {
    let SyncStatus::Deletions { planned, here, .. } = state.status else { return Vec::new() };
    let (side, options): (&str, &[(&str, Deletions)]) = match state.backup {
        true => ("", &[("deleteCopy", Deletions::Allow)]),
        false => (side(planned, here), &[("restore", Deletions::Restore), ("deleteAll", Deletions::Allow)]),
    };
    let option = |&(key, deletions): &(&str, Deletions)| {
        let pick = Button::new(t(&format!("settings.sync.{key}Button")), Action::SyncDeletions(state.cloud, deletions));
        let hint = t(&format!("settings.sync.{key}Hint{side}"));
        info(t(&format!("settings.sync.{key}")), Some(hint), Control::Buttons(vec![if deletions == Deletions::Restore { pick.primary() } else { pick }]))
    };
    options.iter().map(option).collect()
}
