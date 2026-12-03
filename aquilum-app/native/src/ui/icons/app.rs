use super::{Icon, Shape};

pub const SETTINGS_2: Icon = Icon::lucide(&[
    Shape::Path("M14 17H5"),
    Shape::Path("M19 7h-9"),
    Shape::Circle { cx: 17.0, cy: 17.0, r: 3.0 },
    Shape::Circle { cx: 7.0, cy: 7.0, r: 3.0 },
]);
pub const SETTINGS: Icon = Icon::lucide(&[
    Shape::Path(
        "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 \
         2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 \
         1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 \
         2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915",
    ),
    Shape::Circle { cx: 12.0, cy: 12.0, r: 3.0 },
]);
pub const PANEL_LEFT: Icon =
    Icon::lucide(&[Shape::Rect { x: 3.0, y: 3.0, w: 18.0, h: 18.0, rx: 2.0 }, Shape::Path("M9 3v18")]);
pub const PANEL_RIGHT: Icon =
    Icon::lucide(&[Shape::Rect { x: 3.0, y: 3.0, w: 18.0, h: 18.0, rx: 2.0 }, Shape::Path("M15 3v18")]);
pub const SEARCH: Icon = Icon::lucide(&[Shape::Path("m21 21-4.34-4.34"), Shape::Circle { cx: 11.0, cy: 11.0, r: 8.0 }]);
pub const SEARCH_X: Icon = Icon::lucide(&[
    Shape::Path("m13.5 8.5-5 5"),
    Shape::Path("m8.5 8.5 5 5"),
    Shape::Circle { cx: 11.0, cy: 11.0, r: 8.0 },
    Shape::Path("m21 21-4.3-4.3"),
]);
pub const HOUSE: Icon = Icon::lucide(&[
    Shape::Path("M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"),
    Shape::Path("M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"),
]);
pub const MONITOR: Icon = Icon::lucide(&[
    Shape::Rect { x: 2.0, y: 3.0, w: 20.0, h: 14.0, rx: 2.0 },
    Shape::Path("M8 21h8"),
    Shape::Path("M12 17v4"),
]);
pub const PLUG: Icon = Icon::lucide(&[
    Shape::Path("M12 22v-5"),
    Shape::Path("M15 8V2"),
    Shape::Path("M17 8a1 1 0 0 1 1 1v4a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1z"),
    Shape::Path("M9 8V2"),
]);
pub const CLOUD: Icon = Icon::lucide(&[Shape::Path("M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z")]);
pub const CLOUD_OFF: Icon = Icon::lucide(&[
    Shape::Path("m2 2 20 20"),
    Shape::Path("M5.782 5.782A7 7 0 0 0 9 19h8.5a4.5 4.5 0 0 0 1.307-.193"),
    Shape::Path("M21.532 16.5A4.5 4.5 0 0 0 17.5 10h-1.79A7.008 7.008 0 0 0 10 5.07"),
]);
pub const REFRESH_CW: Icon = Icon::lucide(&[
    Shape::Path("M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"),
    Shape::Path("M21 3v5h-5"),
    Shape::Path("M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"),
    Shape::Path("M8 16H3v5"),
]);
pub const POWER: Icon =Icon::lucide(&[Shape::Path("M12 2v10"), Shape::Path("M18.4 6.6a9 9 0 1 1-12.77.04")]);
pub const MIC: Icon = Icon::lucide(&[Shape::Path("M12 19v3"), Shape::Path("M19 10v2a7 7 0 0 1-14 0v-2"), Shape::Rect { x: 9.0, y: 2.0, w: 6.0, h: 13.0, rx: 3.0 }]);
pub const MIC_OFF: Icon = Icon::lucide(&[
    Shape::Path("M2 2l20 20"),
    Shape::Path("M18.89 13.23A7.12 7.12 0 0 0 19 12v-2"),
    Shape::Path("M5 10v2a7 7 0 0 0 12 5"),
    Shape::Path("M15 9.34V5a3 3 0 0 0-5.68-1.33"),
    Shape::Path("M9 9v3a3 3 0 0 0 5.12 2.12"),
    Shape::Path("M12 19v3"),
]);
const SPEAKER: &str = "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z";
pub const VOLUME: Icon = Icon::lucide(&[Shape::Path(SPEAKER), Shape::Path("M16 9a5 5 0 0 1 0 6"), Shape::Path("M19.364 18.364a9 9 0 0 0 0-12.728")]);
pub const VOLUME_OFF: Icon = Icon::lucide(&[Shape::Path(SPEAKER), Shape::Path("M22 9l-6 6"), Shape::Path("M16 9l6 6")]);
pub const PLAY: Icon = Icon::lucide(&[Shape::Path("M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z")]);
pub const PAUSE: Icon = Icon::lucide(&[Shape::Rect { x: 14.0, y: 3.0, w: 5.0, h: 18.0, rx: 1.0 }, Shape::Rect { x: 5.0, y: 3.0, w: 5.0, h: 18.0, rx: 1.0 }]);
pub const MAXIMIZE: Icon = Icon::lucide(&[Shape::Path("M8 3H5a2 2 0 0 0-2 2v3"), Shape::Path("M21 8V5a2 2 0 0 0-2-2h-3"), Shape::Path("M3 16v3a2 2 0 0 0 2 2h3"), Shape::Path("M16 21h3a2 2 0 0 0 2-2v-3")]);
pub const MINIMIZE: Icon = Icon::lucide(&[Shape::Path("M8 3v3a2 2 0 0 1-2 2H3"), Shape::Path("M21 8h-3a2 2 0 0 1-2-2V3"), Shape::Path("M3 16h3a2 2 0 0 1 2 2v3"), Shape::Path("M16 21v-3a2 2 0 0 1 2-2h3")]);
pub const KEYBOARD: Icon = Icon::lucide(&[
    Shape::Path("M10 8h.01"),
    Shape::Path("M12 12h.01"),
    Shape::Path("M14 8h.01"),
    Shape::Path("M16 12h.01"),
    Shape::Path("M18 8h.01"),
    Shape::Path("M6 8h.01"),
    Shape::Path("M7 16h10"),
    Shape::Path("M8 12h.01"),
    Shape::Rect { x: 2.0, y: 4.0, w: 20.0, h: 16.0, rx: 2.0 },
]);
pub const X: Icon = Icon::lucide(&[Shape::Path("M18 6 6 18"), Shape::Path("m6 6 12 12")]);
pub const CHECK: Icon = Icon::lucide(&[Shape::Path("M20 6 9 17l-5-5")]);
pub const MINUS: Icon = Icon::lucide(&[Shape::Path("M5 12h14")]);
pub const PLUS: Icon = Icon::lucide(&[Shape::Path("M5 12h14"), Shape::Path("M12 5v14")]);
pub const MORE_HORIZONTAL: Icon = Icon::lucide(&[
    Shape::Circle { cx: 12.0, cy: 12.0, r: 1.0 },
    Shape::Circle { cx: 19.0, cy: 12.0, r: 1.0 },
    Shape::Circle { cx: 5.0, cy: 12.0, r: 1.0 },
]);
