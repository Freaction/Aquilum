use super::lab::{Fault, Lab, Op};
use super::scenes::{scenes, settle, shared};
use crate::sync::SyncError;

scenes!(
    a_pass_cut_off_from_the_cloud_changes_nothing_and_the_next_one_finishes,
    an_upload_that_fails_is_sent_by_the_next_pass_and_the_rest_goes_at_once,
    a_download_that_fails_writes_nothing_and_arrives_later,
    a_deletion_that_fails_is_repeated_and_nothing_comes_back,
);

const ONE_FILE: [Fault; 3] = [Fault::Offline, Fault::Refused, Fault::Gone];

fn failed(fault: Fault, failed: &[(String, SyncError)]) -> Vec<(String, bool)> {
    failed.iter().map(|(path, error)| (path.clone(), fault.caused(error))).collect()
}

pub fn a_pass_cut_off_from_the_cloud_changes_nothing_and_the_next_one_finishes(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Заметка.md", "было")]);
    laptop.save("Заметка.md", "стало");
    laptop.save("Новая.md", "новая");
    let attempts = cloud.attempts();
    for fault in [Fault::Offline, Fault::Auth] {
        cloud.fail(Op::Any, "", fault);
        for device in [&laptop, &phone] {
            match device.try_sync(cloud) {
                Err(error) => assert!(fault.caused(&error), "{fault:?}: {error}"),
                Ok(outcome) => panic!("{fault:?}: проход без облака прошёл: {:?}", outcome.progress),
            }
        }
        assert_eq!((cloud.text("Заметка.md").as_deref(), cloud.attempts()), (Some("было"), attempts), "{fault:?}: в облако ничего не ушло");
        assert_eq!((phone.read("Заметка.md").as_deref(), phone.read("Новая.md")), (Some("было"), None));
        cloud.heal();
    }
    settle(cloud, &[&laptop, &phone]);
    assert_eq!((phone.read("Заметка.md").as_deref(), phone.read("Новая.md").as_deref()), (Some("стало"), Some("новая")));
}

pub fn an_upload_that_fails_is_sent_by_the_next_pass_and_the_rest_goes_at_once(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Заметка.md", "было")]);
    for (round, fault) in ONE_FILE.into_iter().enumerate() {
        let (new, edit) = (format!("Новая {round}.md"), format!("правка {round}"));
        laptop.save(&new, "новая");
        laptop.save("Заметка.md", &edit);
        cloud.fail(Op::Upload, &new, fault);

        let outcome = laptop.sync(cloud);

        assert_eq!(failed(fault, &outcome.failed), [(new.clone(), true)], "{fault:?}");
        assert_eq!((cloud.text("Заметка.md"), cloud.text(&new)), (Some(edit), None), "{fault:?}: остальное ушло в том же проходе");
        cloud.heal();
        settle(cloud, &[&laptop, &phone]);
        assert_eq!(phone.read(&new).as_deref(), Some("новая"), "{fault:?}");
    }
    laptop.save("Последняя.md", "текст");
    cloud.fail(Op::Upload, "", Fault::Auth);
    assert!(laptop.try_sync(cloud).is_err_and(|error| Fault::Auth.caused(&error)), "отказ входа при отправке останавливает проход");
    cloud.heal();
    settle(cloud, &[&laptop, &phone]);
}

pub fn a_download_that_fails_writes_nothing_and_arrives_later(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Заметка.md", "было")]);
    for (round, fault) in ONE_FILE.into_iter().enumerate() {
        let (new, edit, before) = (format!("Новая {round}.md"), format!("правка {round}"), phone.read("Заметка.md"));
        laptop.save(&new, "новая");
        laptop.save("Заметка.md", &edit);
        assert!(laptop.sync(cloud).failed.is_empty());
        cloud.fail(Op::Download, "", fault);

        let outcome = phone.sync(cloud);

        assert!(!outcome.failed.is_empty() && failed(fault, &outcome.failed).iter().all(|(_, caused)| *caused), "{fault:?}: {:?}", failed(fault, &outcome.failed));
        assert_eq!((phone.read("Заметка.md"), phone.read(&new)), (before, None), "{fault:?}: недокачанное не попадает в базу");
        cloud.heal();
        settle(cloud, &[&laptop, &phone]);
        assert_eq!(phone.read("Заметка.md"), Some(edit), "{fault:?}");
    }
}

pub fn a_deletion_that_fails_is_repeated_and_nothing_comes_back(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Первая.md", "1"), ("Вторая.md", "2"), ("Остаётся.md", "3")]);
    for (note, fault) in [("Первая.md", Fault::Offline), ("Вторая.md", Fault::Refused)] {
        laptop.delete(note);
        cloud.fail(Op::Delete, note, fault);
        for _ in 0..2 {
            let outcome = laptop.sync(cloud);
            assert_eq!(failed(fault, &outcome.failed), [(note.to_owned(), true)], "{fault:?}");
            assert!(laptop.read(note).is_none() && cloud.text(note).is_some(), "{fault:?}: удалённая заметка не вернулась из облака");
        }
        cloud.heal();
        settle(cloud, &[&laptop, &phone]);
        assert!(phone.read(note).is_none() && cloud.text(note).is_none(), "{fault:?}");
    }
    assert_eq!(phone.read("Остаётся.md").as_deref(), Some("3"));
}
