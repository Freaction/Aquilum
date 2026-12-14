use super::device::{Device, EVERYTHING};
use crate::files::gate;
use crate::files::trash::empty_trash_impl;
use crate::history::Source;
use crate::sync::scan::scan;
use crate::sync::Remote;
use std::fs;

macro_rules! scenes {
    ($($name:ident),* $(,)?) => {
        crate::sync::tests::scenes::on!(plain, crate::sync::tests::fake::FakeRemote::default(), $($name),*);
        crate::sync::tests::scenes::on!(listed, crate::sync::tests::fake::FakeRemote::listed(), $($name),*);
        crate::sync::tests::scenes::on!(blind, crate::sync::tests::fake::FakeRemote::blind(), $($name),*);
        crate::sync::tests::scenes::on!(mail, crate::sync::webdav::tests::lab::mail(), $($name),*);
        crate::sync::tests::scenes::on!(nextcloud, crate::sync::webdav::tests::lab::nextcloud(), $($name),*);
        crate::sync::tests::scenes::on!(nginx, crate::sync::webdav::tests::lab::nginx(), $($name),*);
    };
}

macro_rules! on {
    ($cloud:ident, $made:expr, $($name:ident),*) => {
        mod $cloud {
            $(#[test]
            fn $name() {
                super::$name(&$made);
            })*
        }
    };
}
pub(crate) use {on, scenes};

pub fn device() -> Device {
    let device = Device::with(EVERYTHING);
    device.keep_history();
    device
}

pub fn shared(cloud: &dyn Remote, notes: &[(&str, &str)]) -> (Device, Device) {
    let (laptop, phone) = (device(), device());
    for (path, text) in notes {
        fs::create_dir_all(laptop.root.join(path).parent().unwrap()).unwrap();
        laptop.save(path, text);
    }
    settle(cloud, &[&laptop, &phone]);
    (laptop, phone)
}

pub fn calm(cloud: &dyn Remote, devices: &[&Device]) {
    let quiet = (0..8).any(|_| {
        let outcomes: Vec<_> = devices.iter().map(|device| device.sync(cloud)).collect();
        outcomes.iter().all(|outcome| outcome.failed.is_empty() && outcome.progress.total == 0)
    });
    assert!(quiet, "устройства не успокоились за 8 кругов");
}

pub fn settle(cloud: &dyn Remote, devices: &[&Device]) {
    calm(cloud, devices);
    let states: Vec<_> = devices.iter().map(|device| device.state()).collect();
    assert!(states.windows(2).all(|pair| pair[0] == pair[1]), "устройства разошлись: {states:#?}");
}

impl Device {
    pub fn state(&self) -> Vec<(String, String)> {
        let files = scan(&self.root, self.scope.get()).unwrap();
        let mut state: Vec<_> = files.into_iter().map(|file| (String::from_utf8_lossy(&fs::read(self.root.join(&file.path)).unwrap()).into_owned(), file.path)).map(|(text, path)| (path, text)).collect();
        state.sort();
        state
    }

    pub fn trash_notes(&self) -> Vec<String> {
        self.state().into_iter().map(|(path, _)| path).filter(|path| path.starts_with(".trash/") && !path.starts_with(".trash/.aquilum/")).collect()
    }

    pub fn restore(&self, trashed: &str) {
        gate::restore(&self.core, &self.root, &self.root.join(trashed)).unwrap();
    }

    pub fn empty_trash(&self) {
        empty_trash_impl(&self.root).unwrap();
    }

    pub fn rename(&self, from: &str, to: &str) {
        gate::rename(&self.core, &self.root.join(from), &self.root.join(to)).unwrap();
    }

    pub fn version_files(&self, note: &str) -> Vec<String> {
        let inside = format!(".aquilum/history/{note}/");
        self.state().into_iter().map(|(path, _)| path).filter(|path| path.starts_with(&inside) && !path.ends_with(".name")).collect()
    }

    pub fn restore_version(&self, note: &str, file: &str) {
        let id = file.rsplit('/').next().unwrap();
        gate::restore_version(&self.core, &self.root.join(note), id, Source::Me, None).unwrap();
    }
}
