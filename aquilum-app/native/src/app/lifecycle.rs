use super::*;

impl App {
    pub fn title(&self) -> String {
        let title = match &self.note {
            Some(note) => format!("{} — Aquilum", note.path.file_stem().unwrap_or_default().to_string_lossy()),
            None => "Aquilum".to_owned(),
        };
        if self.spoken.active() { crate::i18n::t_with("dictation.title", &[("title", &title)]) } else { title }
    }

    pub fn deadline(&self) -> Option<Instant> {
        [self.note.as_ref().and_then(Note::deadline), self.view_due, self.hold, self.reader_due(), self.away_deadline(), self.embeds.as_ref().and_then(embeds::Embeds::due)].into_iter().flatten().min()
    }

    pub fn tick(&mut self, root: &mut RenderRoot, now: Instant) {
        if self.view_due.is_some_and(|t| t <= now) {
            self.flush_view();
        }
        self.settle_reader(root, now);
        self.tick_away(now);
        if let Some(embeds) = &self.embeds {
            embeds.tick(now);
        }
        if let Some(note) = self.note.as_mut()
            && note.tick(&self.workspace.core, &self.text, now)
        {
            self.refresh_save_error(root);
        }
        if let Some(text) = self.note.as_mut().and_then(crate::note::Note::take_replaced) {
            self.set_text(root, text);
            self.refresh_save_error(root);
        }
    }

    pub fn scale(&self) -> f64 {
        self.interface.scale()
    }

    pub fn zoom(&mut self, up: bool) -> bool {
        let step = if up { SCALE_STEP } else { -SCALE_STEP };
        self.interface.set_scale(self.interface.scale() + step)
    }

    pub fn window_focused(&self) {
        if self.spelling.used() || cfg!(target_os = "android") {
            self.look_up_dictionaries();
        }
    }

    pub fn window_unfocused(&mut self) {
        self.commit_note();
    }

    pub fn persist(&mut self) {
        self.tree.keep_offset();
        self.flush_view();
        self.flush_away();
        match &mut self.note {
            Some(note) => note.flush(&self.workspace.core, &self.text),
            None => crate::disk::wait(),
        }
    }

    pub fn leave(&mut self) {
        self.persist();
        self.workspace.core.sync.request(std::time::Duration::ZERO);
    }

    pub fn shutdown(&mut self) {
        self.persist();
        self.dictation.leave();
        for chore in self.chores.drain(..) {
            let _ = chore.join();
        }
        #[cfg(target_os = "android")]
        crate::external_api::unregister(&self.workspace.core);
        self.workspace.core.shutdown();
    }

    pub(in crate::app) fn own(&mut self, chore: Option<std::thread::JoinHandle<()>>) {
        self.chores.retain(|chore| !chore.is_finished());
        self.chores.extend(chore);
    }

    pub fn hold_due(&mut self, now: Instant) -> bool {
        self.hold.is_some_and(|until| until <= now) && self.hold.take().is_some()
    }

    pub fn holding(&mut self) -> bool {
        let loading = self.opening.is_some() || self.embeds.as_ref().is_some_and(embeds::Embeds::busy);
        if !loading || self.hold.is_some_and(|until| until <= Instant::now()) {
            self.hold = None;
        }
        self.hold.is_some()
    }

    pub fn editor_id(&self) -> Option<WidgetId> {
        self.note_ids.as_ref().map(|ids| ids.body.id())
    }

    #[cfg(target_os = "android")]
    pub fn viewing(&self) -> bool {
        matches!(self.popup, Some(Popup::Viewer { .. }))
    }

    #[cfg(any(target_os = "android", test))]
    pub fn take_keyboard(&mut self) -> bool {
        std::mem::take(&mut self.keyboard)
    }

    pub fn restore(&mut self, root: &mut RenderRoot) {
        self.show_active(root);
    }

    pub fn forget_session(&mut self) {
        self.session = None;
        self.tabs = Tabs::default();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.shutdown();
    }
}
