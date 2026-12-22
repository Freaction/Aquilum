use super::*;

impl App {
    #[cfg(target_os = "android")]
    pub fn recheck_words(&self) {
        self.spelling.touch();
    }

    fn offer_fixes(&self, root: &mut RenderRoot) {
        if let Some((_, editor, commands)) = &self.editor_menu
            && let Some(editor_requests::EditorCommand::Learn(word)) = commands.first()
            && self.spelling.guessed(word)
        {
            root.edit_widget(*editor, |mut editor| crate::ui::editor::TextEditor::reopen_menu(&mut editor.downcast()));
        }
    }

    pub fn on_core_events(&mut self, root: &mut RenderRoot) -> bool {
        let mut title = false;
        while let Ok(picked) = self.picked_rx.try_recv() {
            title |= self.on_picked(root, picked);
        }
        self.refresh_covers(root);
        let requests = self.embeds.as_ref().map(embeds::Embeds::take_requests).unwrap_or_default();
        for request in requests {
            title |= self.on_editor_request(root, request);
        }
        let respelled = self.spelling.take_changed();
        if respelled {
            self.offer_fixes(root);
        }
        if (self.embeds.as_ref().is_some_and(embeds::Embeds::take_changed) || respelled)
            && let Some(ids) = &self.note_ids
        {
            ids.body.edit(root, |mut body| crate::ui::editor::TextEditor::refresh_embeds(&mut body));
        }
        self.tree.poll(root);
        self.on_panel_results(root);
        self.on_search_results(root);
        self.on_home_resolved(root);
        self.on_link_titles(root);
        self.on_graph_results(root);
        title |= self.on_opened(root);
        let dictating = self.spoken.active();
        self.on_dictation(root);
        title |= dictating != self.spoken.active();
        self.on_update(root);
        self.on_retention_done(root);
        self.undo_failed_renames(root);
        self.poll_find(root);
        self.poll_reader(root);
        self.poll_cloud(root);
        let mut links_changed = false;
        let mut history_changed = false;
        let mut changed = Vec::new();
        let mut edited: Vec<PathBuf> = Vec::new();
        let mut rescan = false;
        let mut navigations = Vec::new();
        for event in self.workspace.drain_events() {
            match event {
                CoreEvent::Navigate(navigation) => navigations.push(navigation),
                CoreEvent::SyncChanged => {
                    self.refresh_section(root, crate::ui::settings::schema::Section::Sync);
                    crate::system::show_sync(&self.workspace.core.sync);
                }
                CoreEvent::Settle(done) => {
                    if let Some(note) = &mut self.note {
                        note.flush(&self.workspace.core, &self.text);
                    }
                    self.flush_away();
                    let _ = done.send(());
                }
                CoreEvent::WorkspaceRescanned => rescan = true,
                CoreEvent::WorkspaceChanged(paths) => changed.extend(paths.into_iter().map(PathBuf::from)),
                CoreEvent::ContentChanged(paths) => edited.extend(paths.into_iter().map(PathBuf::from)),
                CoreEvent::LinksChanged => links_changed = true,
                CoreEvent::NoteHistoryChanged(changed) => {
                    history_changed |= self.tabs.active().path() == Some(Path::new(&changed.path));
                }
                CoreEvent::NotesRelocated(relocation) => {
                    for moved in &relocation.moves {
                        self.follow_move(root, Path::new(&moved.from), Path::new(&moved.to));
                        changed.push(PathBuf::from(&moved.from));
                        changed.push(PathBuf::from(&moved.to));
                    }
                    let removed: Vec<PathBuf> = relocation.removed.iter().map(PathBuf::from).collect();
                    title |= self.close_missing_tabs(root, &removed);
                    changed.extend(removed);
                }
            }
        }
        let shown = changed.len();
        changed.retain(|path| !aquilum_core::spelling::holds(path));
        if rescan || changed.len() < shown {
            self.look_up_dictionaries();
        }
        if rescan || !changed.is_empty() || !edited.is_empty() {
            let touched: Vec<PathBuf> = changed.iter().chain(&edited).cloned().collect();
            crate::reader::forget_titles(|path| rescan || touched.iter().any(|touched| touched == path));
            if let Some(embeds) = &self.embeds {
                embeds.forget_paths(&touched);
            }
            if let Some(note) = self.note.as_mut().filter(|n| rescan || touched.iter().any(|p| n.is(p)))
                && let Some(text) = note.reload()
            {
                self.set_text(root, text);
            }
            self.reload_away(&touched, rescan);
        }
        if rescan {
            self.tree.reload(root);
            let vault: Vec<PathBuf> = self.tree.root().map(Path::to_path_buf).into_iter().collect();
            title |= self.close_missing_tabs(root, &vault);
        } else if !changed.is_empty() {
            self.tree.paths_changed(root, &changed);
            title |= self.close_missing_tabs(root, &changed);
        }
        for navigation in navigations {
            title |= match navigation {
                Navigation::Note { path, disposition } => self.open_in(root, PathBuf::from(path), matches!(disposition, Disposition::NewTab)),
                Navigation::Workspace { path } => self.switch_workspace(root, PathBuf::from(path)).title,
            };
        }
        if links_changed {
            if let Some(embeds) = &self.embeds {
                embeds.forget_queries();
            }
            self.refresh_home();
            self.graph_links_changed();
            self.search_index_changed();
            if self.panel_mode() != crate::links::Mode::History {
                self.request_panel(root);
            }
        }
        if history_changed {
            self.refresh_history(root);
        }
        title
    }
}
