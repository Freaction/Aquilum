use aquilum_core::settings::models::AppConfig;
use masonry::app::RenderRoot;
use masonry::kurbo::Point;

use super::{Scene, sync_dialog};
use crate::spelling::{Files, Listed};
use crate::ui::settings::schema::{Context, Section};
use crate::ui::settings;
use crate::ui::snapshot::shell_with;

fn show(root: &mut RenderRoot, config: &AppConfig, section: Section) {
    let (layer, _) = settings::dialog(config, &Context::new(1.0), section);
    root.add_layer(layer, Point::ORIGIN);
}

pub(super) fn primary(scene: &Scene, config: &AppConfig) {
    let (mut root, _) = scene.shell();
    show(&mut root, config, Section::Ui);
    scene.save(&mut root, "primary");
}

pub(super) fn snapshots(scene: &Scene, config: &AppConfig) {
    for scale in [1.75, 1.75 * 1.05] {
        let (mut root, _) = shell_with(scene.vault, scale, scale);
        show(&mut root, config, Section::Ui);
        scene.save(&mut root, &format!("scaled-{}", (scale * 100.0).round()));
    }
    for section in [Section::Ui, Section::Editor, Section::Shortcuts, Section::Mcp, Section::System, Section::Trash] {
        let (mut root, _) = scene.shell();
        show(&mut root, config, section);
        scene.save(&mut root, &format!("settings-{}", section.key()));
    }
}

pub(super) fn spelling(scene: &Scene, config: &AppConfig) {
    let own = |name: &str, whole: bool| Listed { name: name.into(), files: Some(Files { folder: Default::default(), stamps: [Some(std::time::UNIX_EPOCH), whole.then_some(std::time::UNIX_EPOCH)] }), on: whole, fetched: false };
    let fetched = |name: &str, whole: bool| Listed { on: true, fetched: true, ..own(name, whole) };
    let platforms: [(&str, Vec<&str>, Vec<Listed>); 4] = [("android", Vec::new(), vec![fetched("en", false), fetched("ru", true), own("pl_PL", true)]), ("windows", vec!["en-US", "ru-RU"], Vec::new()), ("linux", vec!["de_DE_frami", "en_US", "ru_RU", "uk_UA"], vec![own("medical_terms_2024", false), own("pl_PL", true)]), ("empty", Vec::new(), Vec::new())];
    for (platform, system, uploaded) in platforms {
        sync_dialog::both(scene, config, Section::Spelling, &format!("spelling-{platform}"), |compact| {
            let mut ctx = Context::new(1.0);
            (ctx.compact, ctx.workspace) = (compact, Some("NeuroNet".into()));
            let system = system.iter().map(|name| Listed { name: (*name).into(), files: None, on: *name != "uk_UA", fetched: false });
            ctx.dictionaries = (system.chain(uploaded.iter().cloned()).collect(), (platform == "empty").then(|| "старый.oxt не загружен: словаря внутри нет".to_owned()));
            ctx.words = (0..if platform == "linux" { 90 } else { 4 }).map(|at| ["Аквилум", "вики-ссылка", "дейлик", "Хетцнер"][at % 4].to_owned()).collect();
            ctx
        });
    }
}
