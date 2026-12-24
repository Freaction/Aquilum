use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Destination {
    name: String,
    target: imp::Target,
}

impl fmt::Display for Destination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl Destination {
    pub fn write(&self, mut from: impl Read) -> Result<(), String> {
        let written = imp::open(&self.target).and_then(|mut file| {
            let length = std::io::copy(&mut from, &mut file)?;
            let _ = file.set_len(length);
            Ok(())
        });
        written.map_err(|error| error.to_string())
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;

    pub type Target = PathBuf;

    impl Destination {
        pub fn file(path: PathBuf) -> Self {
            Destination { name: path.display().to_string(), target: path }
        }
    }

    pub(super) fn open(path: &Path) -> std::io::Result<File> {
        File::options().write(true).create(true).truncate(false).open(path)
    }

    pub fn pick_file(filter: &str, extensions: &[&str]) -> Option<PathBuf> {
        rfd::FileDialog::new().add_filter(filter, extensions).pick_file()
    }

    pub fn pick_folder(start: Option<&Path>) -> Option<PathBuf> {
        let picker = rfd::FileDialog::new();
        match start {
            Some(start) => picker.set_directory(start),
            None => picker,
        }
        .pick_folder()
    }

    pub fn save_file(name: &str) -> Option<Destination> {
        let dialog = rfd::FileDialog::new().set_file_name(name);
        match crate::images::extension(name) {
            Some(extension) => dialog.add_filter(extension.to_uppercase(), &[extension]),
            None => dialog,
        }
        .save_file()
        .map(Destination::file)
    }

    pub fn confirm(title: &str, text: &str) -> bool {
        rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes
    }

    pub fn alert(text: &str) {
        rfd::MessageDialog::new().set_title("Aquilum").set_description(text).set_level(rfd::MessageLevel::Error).show();
    }
}

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use crate::android::documents;

    pub type Target = String;

    pub(super) fn open(uri: &str) -> std::io::Result<File> {
        documents::open(uri, "w")
    }

    pub fn pick_file(_: &str, extensions: &[&str]) -> Option<PathBuf> {
        documents::pick(extensions)
    }

    pub fn pick_folder(_: Option<&Path>) -> Option<PathBuf> {
        documents::pick_folder()
    }

    pub fn save_file(name: &str) -> Option<Destination> {
        documents::create(name).map(|uri| Destination { name: name.to_owned(), target: uri })
    }

    pub fn confirm(_: &str, _: &str) -> bool {
        false
    }
}

pub use imp::*;
