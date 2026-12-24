#[cfg(target_os = "android")]
mod android;
mod clock;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod player;
mod progress;
#[cfg(test)]
mod tests;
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
use self::android::Engine;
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
    pub serial: u64,
}

thread_local! {
    static PLAYERS: RefCell<HashMap<PathBuf, Player>> = RefCell::new(HashMap::new());
}

pub fn state(path: &Path) -> Option<State> {
    PLAYERS.with(|p| p.borrow().get(path).map(Player::shown))
}

pub fn open(path: &Path, memory: impl FnOnce() -> Memory) -> bool {
    PLAYERS.with(|players| {
        let mut players = players.borrow_mut();
        if !players.contains_key(path) {
            let Some(engine) = Engine::open(path) else { return false };
            players.insert(path.to_path_buf(), Player::new(engine, memory()));
        }
        true
    })
}

pub fn toggle(path: &Path, memory: impl FnOnce() -> Memory) -> bool {
    let opened = open(path, memory);
    PLAYERS.with(|players| {
        if let Some(player) = players.borrow_mut().get_mut(path) {
            player.tell(Engine::toggle);
        }
    });
    opened
}

pub fn seek(path: &Path, fraction: f64) {
    PLAYERS.with(|players| {
        if let Some(player) = players.borrow_mut().get_mut(path) {
            player.seek(fraction);
        }
    });
}

pub fn fit(path: &Path, size: Option<(u32, u32)>) -> bool {
    PLAYERS.with(|players| players.borrow_mut().get_mut(path).is_some_and(|player| player.engine.fit(size)))
}

#[cfg(not(target_os = "android"))]
impl Engine {
    fn fit(&mut self, _size: Option<(u32, u32)>) -> bool {
        false
    }

    fn waits(&self) -> bool {
        false
    }
}

pub fn mute(path: &Path) {
    PLAYERS.with(|players| {
        if let Some(player) = players.borrow_mut().get_mut(path) {
            player.tell(Engine::mute);
        }
    });
}

pub fn tick(paths: &[PathBuf]) -> (bool, bool) {
    PLAYERS.with(|players| {
        let mut players = players.borrow_mut();
        let (mut changed, mut busy) = (false, false);
        for path in paths {
            if let Some(player) = players.get_mut(path) {
                changed |= player.tick();
                busy |= player.busy();
            }
        }
        (changed, busy)
    })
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
        tick(&self.0)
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

