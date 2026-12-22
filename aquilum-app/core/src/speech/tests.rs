use super::catalog::Library;
use super::unpack::unpack;
use super::{installed, missing_bytes, tidy, unfinished, Tier};
use bzip2::write::BzEncoder;
use std::fs;
use std::path::Path;

fn archive(path: &Path, files: &[(&str, usize)]) {
    let encoder = BzEncoder::new(fs::File::create(path).unwrap(), bzip2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (name, bytes) in files {
        let data = vec![7_u8; *bytes];
        let mut header = tar::Header::new_gnu();
        header.set_size(*bytes as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, format!("pack/lib/{name}"), data.as_slice()).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
}

fn sized(root: &Path, folder: &str, name: &str, bytes: u64) {
    fs::create_dir_all(root.join(folder)).unwrap();
    fs::File::create(root.join(folder).join(name)).unwrap().set_len(bytes).unwrap();
}

fn light(root: &Path) {
    for model in Tier::Light.models() {
        model.files.iter().for_each(|item| sized(root, model.folder, item.name, item.bytes));
    }
}

#[test]
fn tiers_round_trip_through_their_keys() {
    for tier in Tier::ALL {
        assert_eq!(Tier::from_key(tier.key()), tier);
    }
    assert_eq!(Tier::from_key("unknown"), Tier::Accurate);
}

#[test]
fn only_the_two_engine_libraries_are_unpacked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("engine.tar.bz2");
    archive(&path, &[("runtime.dll", 300), ("unused.lib", 50), ("api.dll", 120)]);
    let runtime = Library { name: "runtime.dll", bytes: 300 };
    let api = Library { name: "api.dll", bytes: 120 };
    unpack(&path, "", [&runtime, &api], dir.path()).unwrap();
    let mut names: Vec<String> = fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["api.dll", "engine.tar.bz2", "runtime.dll"]);
}

#[test]
fn a_size_mismatch_leaves_no_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("engine.tar.bz2");
    archive(&path, &[("runtime.dll", 300), ("api.dll", 120)]);
    let runtime = Library { name: "runtime.dll", bytes: 301 };
    let api = Library { name: "api.dll", bytes: 120 };
    assert!(unpack(&path, "", [&runtime, &api], dir.path()).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn the_libraries_come_from_the_folder_of_this_processor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("engine.tar.bz2");
    archive(&path, &[("x86/runtime.so", 30), ("arm64-v8a/runtime.so", 300), ("x86/api.so", 12), ("arm64-v8a/api.so", 120)]);
    let runtime = Library { name: "runtime.so", bytes: 300 };
    let api = Library { name: "api.so", bytes: 120 };
    unpack(&path, "arm64-v8a", [&runtime, &api], dir.path()).unwrap();
    assert_eq!(fs::metadata(dir.path().join("api.so")).unwrap().len(), 120);
}

#[test]
fn an_unfinished_download_or_an_old_draft_is_cleared_away_entirely() {
    use super::catalog::DRAFT;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("speech");
    for (folder, name) in [(DRAFT.folder, "en-ru-uk.tzf.gz.part"), ("draft", "encoder.int8.onnx"), ("english", "tokens.txt"), ("final", "encoder.int8.onnx")] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join(name), b"half").unwrap();
    }
    assert_eq!(installed(&root), None);
    assert!(missing_bytes(&root, Tier::Light) < missing_bytes(&root, Tier::Accurate));
    assert!(Tier::Light.installed_bytes() < Tier::Accurate.installed_bytes());
    tidy(&root);
    assert!(!root.exists());
}

#[test]
fn cleanup_keeps_the_draft_and_drops_an_outdated_accurate_model() {
    use super::catalog::{ENGINE, ENGINE_FOLDER, FINAL};
    let Some(engine) = ENGINE.as_ref() else { return };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for item in engine.files() {
        sized(root, ENGINE_FOLDER, item.name, item.bytes);
    }
    sized(root, "removed", "model.conf", 1_024);
    light(root);
    for item in FINAL.files {
        sized(root, FINAL.folder, item.name, item.bytes + 1);
    }
    assert_eq!(installed(root), Some(Tier::Light));
    tidy(root);
    assert_eq!(installed(root), Some(Tier::Light));
    assert!(!root.join(FINAL.folder).exists());
    assert!(!root.join("removed").exists(), "папка убранной из каталога модели осталась на диске");
    for item in FINAL.files {
        sized(root, FINAL.folder, item.name, item.bytes);
    }
    tidy(root);
    assert_eq!(installed(root), Some(Tier::Accurate));
    assert_eq!(missing_bytes(root, Tier::Accurate), 0);
    fs::remove_dir_all(root.join(ENGINE_FOLDER)).unwrap();
    tidy(root);
    assert_eq!(installed(root), engine.archive.is_none().then_some(Tier::Accurate));
    assert_eq!(missing_bytes(root, Tier::Accurate), engine.archive.as_ref().map_or(0, |archive| archive.bytes), "без движка стёрлись модели");
}

#[test]
fn a_restart_finds_the_download_it_interrupted() {
    use super::catalog::FINAL;
    let encoder = &FINAL.files[0];
    let part = format!("{}.part", encoder.name);
    let whole: Vec<(&str, u64)> = FINAL.files.iter().map(|item| (item.name, item.bytes)).collect();
    let cases: [(&str, bool, &[(&str, u64)], [bool; 2]); 7] = [
        ("ничего не ставили", false, &[], [false, false]),
        ("стоит лёгкая, точную не качали", true, &[], [false, false]),
        ("оборвался первый файл точной", true, &[(&part, 1_000)], [false, true]),
        ("оборвалось между файлами", true, &[(encoder.name, encoder.bytes)], [false, true]),
        ("файл точной от прошлой версии", true, &[(encoder.name, encoder.bytes + 1)], [false, true]),
        ("оборвалась самая первая загрузка", false, &[(&part, 1_000)], [false, true]),
        ("всё докачано", true, &whole, [false, false]),
    ];
    for (name, ready, files, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        if ready {
            light(dir.path());
        }
        files.iter().for_each(|&(file, bytes)| sized(dir.path(), FINAL.folder, file, bytes));
        assert_eq!(Tier::ALL.map(|tier| unfinished(dir.path(), tier)), expected, "{name}");
    }
}
