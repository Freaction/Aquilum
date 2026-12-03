#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod player;
mod progress;
#[cfg(target_os = "android")]
mod stub;
#[cfg(target_os = "windows")]
mod windows;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use masonry::peniko::ImageBrush;

pub use self::player::Memory;
use self::player::Player;

#[cfg(target_os = "linux")]
use self::linux::Engine;
#[cfg(target_os = "macos")]
use self::macos::Engine;
#[cfg(target_os = "android")]
use self::stub::Engine;
#[cfg(target_os = "windows")]
use self::windows::Engine;

pub fn poster(path: &Path) -> Option<ImageBrush> {
    Engine::poster(path)
}

const MOVED: f64 = 0.05;

#[derive(Clone, Debug, Default)]
pub struct State {
    pub frame: Option<ImageBrush>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub muted: bool,
}

thread_local! {
    static PLAYERS: RefCell<HashMap<PathBuf, Player>> = RefCell::new(HashMap::new());
}

pub fn state(path: &Path) -> Option<State> {
    PLAYERS.with(|p| p.borrow().get(path).map(|player| player.state.clone()))
}

pub fn toggle(path: &Path, memory: impl FnOnce() -> Memory) -> bool {
    PLAYERS.with(|players| {
        let mut players = players.borrow_mut();
        if !players.contains_key(path) {
            let Some(engine) = Engine::open(path) else { return false };
            players.insert(path.to_path_buf(), Player::new(engine, memory()));
        }
        if let Some(player) = players.get_mut(path) {
            player.engine.toggle();
            player.tick();
        }
        true
    })
}

pub fn seek(path: &Path, fraction: f64) {
    PLAYERS.with(|players| {
        if let Some(player) = players.borrow_mut().get_mut(path) {
            player.progress.moved_by_hand();
            player.engine.seek(fraction);
            player.tick();
        }
    });
}

pub fn mute(path: &Path) {
    PLAYERS.with(|players| {
        if let Some(player) = players.borrow_mut().get_mut(path) {
            player.engine.mute();
            player.tick();
        }
    });
}

pub fn forget(paths: &[PathBuf]) {
    let _ = PLAYERS.try_with(|players| players.borrow_mut().retain(|path, _| !paths.contains(path)));
}

pub fn close_all() {
    drop(PLAYERS.try_with(|players| std::mem::take(&mut *players.borrow_mut())));
}

#[derive(Default)]
pub struct Owned(Vec<PathBuf>);

impl Owned {
    pub fn add(&mut self, path: PathBuf) {
        if !self.has(&path) {
            self.0.push(path);
        }
    }

    pub fn has(&self, path: &Path) -> bool {
        self.0.iter().any(|p| p == path)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn tick(&self) -> (bool, bool) {
        PLAYERS.with(|players| {
            let mut players = players.borrow_mut();
            let (mut changed, mut playing) = (false, false);
            for path in &self.0 {
                if let Some(player) = players.get_mut(path) {
                    changed |= player.tick();
                    playing |= player.state.playing;
                }
            }
            (changed, playing)
        })
    }

    pub fn stop(&mut self) {
        let paths = std::mem::take(&mut self.0);
        let _ = PLAYERS.try_with(|players| {
            let mut players = players.borrow_mut();
            for path in &paths {
                players.remove(path);
            }
        });
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn plays_a_real_file() {
        let path = std::path::PathBuf::from(std::env::var("AQ_VIDEO").unwrap());
        assert!(super::toggle(&path, super::Memory::default), "движок не открылся");
        assert!(super::state(&path).unwrap().playing);
        super::toggle(&path, super::Memory::default);
        assert!(!super::state(&path).unwrap().playing);
        super::toggle(&path, super::Memory::default);
        assert!(super::state(&path).unwrap().playing);
        let mut owned = super::Owned::default();
        owned.add(path.clone());
        let mut frames = 0;
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(16));
            let (changed, _) = owned.tick();
            if changed && super::state(&path).and_then(|s| s.frame).is_some() {
                frames += 1;
            }
        }
        let state = super::state(&path).unwrap();
        eprintln!("кадров {frames}, позиция {:.2} из {:.2}, играет {}", state.position, state.duration, state.playing);
        assert!(frames > 0);
    }
}
