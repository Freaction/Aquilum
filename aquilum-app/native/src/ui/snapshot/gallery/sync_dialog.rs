use aquilum_core::settings::models::{AppConfig, SyncSettings};
use aquilum_core::sync::{Cloud, Size, SyncStatus};
use masonry::app::RenderRoot;
use masonry::dpi::PhysicalSize;
use masonry::kurbo::Point;

use super::Scene;
use crate::interface::Screen;
use crate::ui::settings;
use crate::ui::settings::schema::{Context, Section};
use crate::ui::snapshot::{save_at, window};

const PHONE_SCALE: f64 = 2.8125;

const STATES: [(&str, usize, bool); 4] = [("here", 1451, false), ("cloud", 0, false), ("both", 700, false), ("backup", 1451, true)];

fn stopped(compact: bool, here: usize, backup: bool) -> Context {
    let mut ctx = Context::new(1.0);
    ctx.compact = compact;
    ctx.workspace = Some("NeuroNet".into());
    for state in &mut ctx.clouds {
        match state.cloud {
            Cloud::Mail => (state.status, state.backup) = (SyncStatus::Deletions { planned: 1451, here, synced: 1453 }, backup),
            Cloud::Yandex if backup => state.status = SyncStatus::Ready,
            _ => {}
        }
    }
    ctx.vault_sync = Some(SyncSettings { enabled: true, trash: true, history: true, ..SyncSettings::default() });
    ctx.sync_size = Size { synced: 155, files: 3 };
    ctx
}

fn show(root: &mut RenderRoot, config: &AppConfig, ctx: &Context, section: Section) {
    let (layer, mut dialog) = settings::dialog(config, ctx, section);
    root.add_layer(layer, Point::ORIGIN);
    dialog.fit(root, Screen { compact: ctx.compact, ..Screen::default() });
    dialog.show_list(root, !ctx.compact);
    root.handle_window_event(masonry::core::WindowEvent::AnimFrame(std::time::Duration::from_secs(1)));
}

pub(super) fn both(scene: &Scene, config: &AppConfig, section: Section, name: &str, ctx: impl Fn(bool) -> Context) {
    for (device, size, scale, compact) in [("desktop", PhysicalSize::new(1280, 800), 1.0, false), ("phone", PhysicalSize::new(1080, 2316), PHONE_SCALE, true)] {
        let (mut root, _tree) = window(scene.vault, scene.data, size, scale);
        show(&mut root, config, &ctx(compact), section);
        save_at(&mut root, &format!("{name}-{device}-{}", scene.suffix), scale);
    }
}

pub(super) fn snapshots(scene: &Scene, config: &AppConfig) {
    for (state, here, backup) in STATES {
        both(scene, config, Section::Sync, &format!("sync-deletions-{state}"), |compact| stopped(compact, here, backup));
    }
}
