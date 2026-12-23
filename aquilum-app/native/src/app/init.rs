use super::*;

impl App {
    pub fn new(workspace: Workspace, initial_text: String) -> Self {
        let memory = workspace.memory();
        let interface = Interface::load(&workspace.data_dir);
        let (session, tabs) = match workspace.root.as_deref().and_then(|root| Session::open(&workspace.core, root)) {
            Some((session, tabs)) => (Some(session), tabs),
            None => (None, Tabs::default()),
        };
        let tree = FileTree::new(memory.clone(), tabs.active().path().map(Path::to_path_buf), Arc::clone(&workspace.wake));
        let navigation = crate::navigation::Navigation::load(memory);
        let (panel_tx, panel_rx) = channel();
        let (search_tx, search_rx) = channel();
        let (picked_tx, picked_rx) = channel();
        let (home_tx, home_rx) = channel();
        let (titles_tx, titles_rx) = channel();
        let workspace_wake = Arc::clone(&workspace.wake);
        let data_dir = workspace.data_dir.clone();
        let auto_update = workspace.core.settings.get_config().updates.auto;
        let spelling = crate::spelling::Spelling::new(Arc::clone(&workspace.core), Arc::clone(&workspace.wake));
        let mut app = App {
            workspace,
            tree,
            chrome: None,
            interface,
            popup: None,
            typing: None,
            sign_in: None,
            graph: graph_page::GraphState::default(),
            reader: None,
            viewer: None,
            suggest_layer: None,
            editor_menu: None,
            find: None,
            note: None,
            opening: None,
            text: crop::Rope::from(initial_text),
            system_dark: false,
            tabs,
            renaming_tab: None,
            rename_field: None,
            session,
            maximized: false,
            listing: None,
            panel_key: None,
            panel_generation: 0,
            outline_scan: Default::default(),
            stats_scan: Default::default(),
            panel_tx,
            panel_rx,
            panel_body: None,
            cleaned_ms: 0,
            retention_done: Arc::default(),
            chores: Vec::new(),
            controls: None,
            window: Size::ZERO,
            resizing: None,
            history: None,
            history_body: None,
            opened_versions: HashMap::new(),
            version_view: None,
            version_notice: None,
            search_tx,
            search_rx,
            vault_error: None,
            note_ids: None,
            hidden: 0,
            view: None,
            view_due: None,
            restore: None,
            embeds: None,
            spelling,
            dictionaries: Default::default(),
            navigation,
            hero_shown: None,
            picked_tx,
            failed_renames: channel(),
            files_undo: file_ops::Journal::default(),
            picked_rx,
            home: None,
            home_tx,
            home_rx,
            home_generation: 0,
            shown: None,
            titles_tx,
            titles_rx,
            hold: None,
            dictation: crate::dictation::Dictation::new(&data_dir, Arc::clone(&workspace_wake)),
            spoken: Default::default(),
            quick: Default::default(),
            keyboard: false,
            updater: crate::updater::Updater::new(data_dir, Arc::clone(&workspace_wake)),
            update: Default::default(),
            open_error: None,
            open_error_ids: None,
            save_error_ids: None,
            pending_reveal: None,
        };
        crate::cover::set_waker(Arc::clone(&app.workspace.wake));
        app.start_index();
        if crate::system::DESKTOP {
            app.workspace.core.apply_mcp_settings();
        }
        if crate::updater::ASKS {
            app.updater.check();
        } else if auto_update {
            app.updater.install();
        }
        app.load_dictation(crate::dictation::Dictation::resume);
        app.refresh_home();
        app.clean_up();
        app
    }
}
