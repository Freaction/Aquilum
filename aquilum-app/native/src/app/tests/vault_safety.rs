use super::*;

#[test]
fn opening_and_leaving_files_of_an_obsidian_vault_never_removes_any() {
    let mut h = Harness::new();
    let names = ["Без названия.md", "Без названия 1.md", "Без названия 1.canvas", "Без названия 2.canvas", "Без названия.base", "Без названия 1 2.base", "().md"];
    let files: Vec<_> = names.iter().map(|name| h.vault.path().join(name)).collect();
    for file in &files {
        std::fs::write(file, "").unwrap();
    }
    h.app.tree.paths_changed(&mut h.root, &files);
    for file in &files {
        h.app.open(&mut h.root, file.clone());
        h.settle();
    }
    h.app.new_tab(&mut h.root);
    h.settle();
    for file in &files {
        assert!(file.exists(), "приложение удалило {}", file.display());
    }
}
