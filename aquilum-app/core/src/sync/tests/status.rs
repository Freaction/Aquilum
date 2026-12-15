use crate::sync::state::State;
use crate::sync::{Outcome, Problem, RemoteError, Space, SyncError, SyncStatus};

fn settled(passed: Result<Vec<(&str, RemoteError)>, RemoteError>) -> SyncStatus {
    let mut state = State::default();
    let passed = passed.map(|failed| Outcome { failed: failed.into_iter().map(|(path, error)| (path.to_owned(), error.into())).collect(), ..Outcome::default() });
    state.settle(passed.map_err(SyncError::from));
    state.status(true)
}

fn offline() -> RemoteError {
    RemoteError::Offline("Dns Failed".into())
}

#[test]
fn a_lost_network_is_no_error() {
    assert_eq!(settled(Err(offline())), SyncStatus::Offline);
    assert_eq!(settled(Ok(vec![("Один.md", offline()), ("Два.md", offline())])), SyncStatus::Offline);
}

#[test]
fn file_errors_are_summed_up_with_the_first_real_one() {
    let failed = vec![("Один.md", offline()), ("Два.md", RemoteError::Failed("Dropbox 400: плохо\nподробности".into())), ("Три.md", RemoteError::Stale)];

    assert_eq!(settled(Ok(failed)), SyncStatus::Unsynced { files: 3, first: "Два.md".into(), problem: Problem::Refused("Dropbox 400: плохо".into()) });
    assert_eq!(settled(Err(RemoteError::Failed("папка пропала".into()))), SyncStatus::Failed(Problem::Refused("папка пропала".into())));
}

#[test]
fn a_full_cloud_is_its_own_status_even_beside_other_failures() {
    let space = Space { files: 3, needed: 300, free: Some(0) };
    let mut state = State::default();
    let failed = vec![("Один.md".to_owned(), RemoteError::Stale.into())];
    state.settle(Ok(Outcome { full: Some(space), failed, ..Outcome::default() }));
    assert_eq!(state.status(true), SyncStatus::Full(space));
    assert!(SyncStatus::Full(space).describe().contains("места"));
}

#[test]
fn every_error_of_a_pass_becomes_one_short_kind_of_problem() {
    use crate::files::error::FileCommandError;
    let conflict = FileCommandError::Conflict { expected_hash: "a".into(), actual_hash: None };
    let cases = [
        (SyncError::Remote(RemoteError::Auth), Problem::Login),
        (SyncError::Remote(RemoteError::Taken), Problem::Taken),
        (SyncError::Remote(RemoteError::Stale), Problem::Changed),
        (SyncError::Changed, Problem::Changed),
        (SyncError::File(conflict), Problem::Changed),
        (SyncError::Remote(RemoteError::Missing), Problem::Gone),
        (SyncError::Remote(RemoteError::Failed("WebDAV 500: сбой\nподробности".into())), Problem::Refused("WebDAV 500: сбой".into())),
        (SyncError::Remote(RemoteError::Full), Problem::Refused("в облаке закончилось место".into())),
        (SyncError::File(std::io::Error::other("нет доступа").into()), Problem::Device("нет доступа".into())),
    ];
    for (error, problem) in cases {
        assert_eq!(Problem::of(&error), problem, "{error}");
        assert!(!problem.to_string().is_empty());
    }
}

#[test]
fn a_choice_about_deletions_does_not_move_to_another_vault() {
    for chosen in [crate::sync::Deletions::Allow, crate::sync::Deletions::Restore] {
        let mut state = State { deletions: chosen, ..State::default() };
        state.restart();
        assert_eq!(state.deletions, crate::sync::Deletions::Guard);
    }
}
