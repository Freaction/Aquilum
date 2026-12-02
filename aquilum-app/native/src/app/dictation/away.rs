use std::path::{Path, PathBuf};
use std::time::Instant;

use aquilum_core::speech::Update;

use aquilum_core::search::paths::same_path;
use masonry::app::RenderRoot;

use super::{App, Phase, Source, text};
use crate::note::Note;

/// Заметка с диктовкой, пока на экране другая: остаётся открытой в фоне, фразы дописываются в конец.
pub(in crate::app) struct Away {
    note: Note,
    text: crop::Rope,
}

impl Away {
    pub(super) fn hear(&mut self, updates: Vec<(Option<Source>, Update)>) {
        for (source, update) in updates {
            let Update::Final(phrase) = update else { continue };
            if phrase.is_empty() {
                continue;
            }
            let end = self.text.byte_len();
            let piece = text::joined(&text::context(&self.text, end), source, &phrase);
            self.text.insert(end, &piece);
            self.note.touch(end..end, piece.len());
            self.note.edit();
        }
    }

    pub(super) fn name(&self) -> String {
        self.note.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    pub(super) fn terms(&self) -> Vec<String> {
        text::terms(&self.name(), &self.text)
    }
}

impl App {
    /// Уходим с заметки: она сохраняется, а если в неё идёт диктовка — не закрывается, а уходит в фон.
    pub(in crate::app) fn keep_dictating(&mut self, note: Option<Note>) -> bool {
        let Some(mut note) = note else { return false };
        let shown = self.note_ids.as_ref().is_some_and(|ids| Some(ids.body.id()) == self.spoken.attached);
        let dictated = self.spoken.phase != Phase::Off && (shown || self.spoken.target.as_deref().is_some_and(|target| note.is(target)));
        note.keep_file(dictated);
        note.commit(&self.workspace.core, &self.text);
        if dictated {
            self.spoken.target = Some(note.path.clone());
            self.spoken.away = Some(Away { note, text: self.text.clone() });
        }
        dictated
    }

    /// Заметку с диктовкой, её папку или всю базу переименовали или перенесли: запись идёт по новому пути.
    pub(in crate::app) fn dictation_moved(&mut self, root: &mut RenderRoot, from: &Path, to: &Path) {
        if let Some(target) = self.spoken.target.as_deref().and_then(|target| moved(target, from, to)) {
            self.spoken.target = Some(target);
        }
        if let Some(away) = &mut self.spoken.away
            && let Some(path) = moved(&away.note.path, from, to)
        {
            away.note.path = path;
            self.refresh_dictation_controls(root);
        }
    }

    /// Фразы пришли, а заметки с диктовкой нет ни на экране, ни в фоне: открыть её с диска, а не терять текст.
    pub(super) fn reopen_dictation_note(&mut self) {
        let Some(target) = self.spoken.target.clone() else { return };
        if self.note.as_ref().is_some_and(|note| note.is(&target)) {
            return;
        }
        match Note::open(target.clone()) {
            Ok((mut note, text)) => {
                note.keep_file(true);
                self.spoken.away = Some(Away { note, text });
            }
            Err(error) => report!("диктовка: заметка {} не открылась: {error}", target.display()),
        }
    }

    pub(in crate::app) fn commit_away(&mut self) {
        if let Some(away) = &mut self.spoken.away {
            away.note.commit(&self.workspace.core, &away.text);
        }
    }

    /// Фоновую заметку правили снаружи (агент через MCP, синхронизация): взять текст с диска, как у открытой.
    pub(in crate::app) fn reload_away(&mut self, touched: &[PathBuf], rescan: bool) {
        if let Some(away) = self.spoken.away.as_mut().filter(|away| rescan || touched.iter().any(|path| away.note.is(path)))
            && let Some(text) = away.note.reload()
        {
            away.text = text;
        }
    }

    /// Возвращаемся к заметке из фона — с тем, что в неё уже надиктовано, без чтения с диска.
    pub(in crate::app) fn come_back(&mut self, path: &Path) -> Option<(Note, crop::Rope)> {
        let mut away = self.spoken.away.take_if(|away| away.note.is(path))?;
        away.note.keep_file(false);
        Some((away.note, away.text))
    }

    pub(in crate::app) fn away_deadline(&self) -> Option<Instant> {
        self.spoken.away.as_ref().and_then(|away| away.note.deadline())
    }

    pub(in crate::app) fn tick_away(&mut self, now: Instant) {
        let Some(away) = &mut self.spoken.away else { return };
        if away.note.tick(&self.workspace.core, &away.text, now)
            && let Some(error) = &away.note.save_error
        {
            report!("диктовка: заметка {} не сохранена: {error}", away.note.path.display());
        }
        if let Some(text) = away.note.take_replaced() {
            away.text = text;
        }
    }

    pub(in crate::app) fn flush_away(&mut self) {
        if let Some(away) = &mut self.spoken.away {
            away.note.flush(&self.workspace.core, &away.text);
        }
    }

    /// Как после «Диктовать» в открытой заметке, без моделей: фразы подаются через `Dictation::hear`.
    #[cfg(test)]
    pub(in crate::app) fn dictate_here(&mut self, root: &mut masonry::app::RenderRoot) {
        let editor = self.note_ids.as_ref().map(|ids| ids.body.id());
        (self.spoken.target, self.spoken.attached) = (self.note.as_ref().map(|note| note.path.clone()), editor);
        self.dictation.hear(Phase::Listening, Vec::new());
        self.on_dictation(root);
    }

    pub(super) fn release_dictation(&mut self) {
        self.flush_away();
        if let Some(away) = self.spoken.away.take() {
            self.drop_quick(&away.note.path, crate::app::quick::blank(away.text.chars()));
        }
        (self.spoken.target, self.spoken.attached) = (None, None);
    }
}

fn moved(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let base = path.ancestors().find(|ancestor| same_path(ancestor, from))?;
    let rest = path.strip_prefix(base).ok()?;
    Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
}
