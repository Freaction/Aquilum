use super::{Icon, Shape};

pub const BAN: Icon = Icon::lucide(&[Shape::Circle { cx: 12.0, cy: 12.0, r: 10.0 }, Shape::Path("M4.929 4.929 19.07 19.071")]);

pub const MARKS: [(&str, Icon); 35] = [
    ("star", Icon::lucide(&[Shape::Path("M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z")])),
    ("heart", Icon::lucide(&[Shape::Path("M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5")])),
    ("bookmark", Icon::lucide(&[Shape::Path("M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z")])),
    ("flag", Icon::lucide(&[Shape::Path("M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528")])),
    ("lightbulb", Icon::lucide(&[Shape::Path("M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"), Shape::Path("M9 18h6"), Shape::Path("M10 22h4")])),
    ("flame", super::FLAME),
    ("zap", super::ZAP),
    ("target", Icon::lucide(&[Shape::Circle { cx: 12.0, cy: 12.0, r: 10.0 }, Shape::Circle { cx: 12.0, cy: 12.0, r: 6.0 }, Shape::Circle { cx: 12.0, cy: 12.0, r: 2.0 }])),
    ("trophy", Icon::lucide(&[Shape::Path("M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2"), Shape::Path("M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2"), Shape::Path("M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3"), Shape::Path("M4 22h16"), Shape::Path("M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z"), Shape::Path("M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3")])),
    ("rocket", Icon::lucide(&[Shape::Path("M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5"), Shape::Path("M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09"), Shape::Path("M9 12a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.4 22.4 0 0 1-4 2z"), Shape::Path("M9 12H4s.55-3.03 2-4c1.62-1.08 5 .05 5 .05")])),
    ("briefcase", Icon::lucide(&[Shape::Path("M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"), Shape::Rect { x: 2.0, y: 6.0, w: 20.0, h: 14.0, rx: 2.0 }])),
    ("graduation-cap", Icon::lucide(&[Shape::Path("M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z"), Shape::Path("M22 10v6"), Shape::Path("M6 12.5V16a6 3 0 0 0 12 0v-3.5")])),
    ("book", Icon::lucide(&[Shape::Path("M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20")])),
    ("calendar", Icon::lucide(&[Shape::Path("M8 2v3"), Shape::Path("M16 2v3"), Shape::Rect { x: 3.0, y: 3.0, w: 18.0, h: 18.0, rx: 2.0 }, Shape::Path("M3 9h18")])),
    ("clock", Icon::lucide(&[Shape::Circle { cx: 12.0, cy: 12.0, r: 10.0 }, Shape::Path("M12 6v6l4 2")])),
    ("archive", Icon::lucide(&[Shape::Rect { x: 2.0, y: 3.0, w: 20.0, h: 5.0, rx: 1.0 }, Shape::Path("M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"), Shape::Path("M10 12h4")])),
    ("inbox", Icon::lucide(&[Shape::Path("M22 L12 L16 L12 L14 L15 L10 L15 L8 L12 L2 L12"), Shape::Path("M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11")])),
    ("lock", Icon::lucide(&[Shape::Rect { x: 3.0, y: 11.0, w: 18.0, h: 11.0, rx: 2.0 }, Shape::Path("M7 11V7a5 5 0 0 1 10 0v4")])),
    ("user", Icon::lucide(&[Shape::Path("M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"), Shape::Circle { cx: 12.0, cy: 7.0, r: 4.0 }])),
    ("users", Icon::lucide(&[Shape::Path("M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"), Shape::Path("M16 3.128a4 4 0 0 1 0 7.744"), Shape::Path("M22 21v-2a4 4 0 0 0-3-3.87"), Shape::Circle { cx: 9.0, cy: 7.0, r: 4.0 }])),
    ("house", super::HOUSE),
    ("globe", Icon::lucide(&[Shape::Circle { cx: 12.0, cy: 12.0, r: 10.0 }, Shape::Path("M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"), Shape::Path("M2 12h20")])),
    ("map-pin", Icon::lucide(&[Shape::Path("M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"), Shape::Circle { cx: 12.0, cy: 10.0, r: 3.0 }])),
    ("plane", Icon::lucide(&[Shape::Path("M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2")])),
    ("image", super::IMAGE),
    ("headphones", Icon::lucide(&[Shape::Path("M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3")])),
    ("film", Icon::lucide(&[Shape::Rect { x: 3.0, y: 3.0, w: 18.0, h: 18.0, rx: 2.0 }, Shape::Path("M7 3v18"), Shape::Path("M3 7.5h4"), Shape::Path("M3 12h18"), Shape::Path("M3 16.5h4"), Shape::Path("M17 3v18"), Shape::Path("M17 7.5h4"), Shape::Path("M17 16.5h4")])),
    ("camera", Icon::lucide(&[Shape::Path("M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z"), Shape::Circle { cx: 12.0, cy: 13.0, r: 3.0 }])),
    ("code", super::CODE_XML),
    ("terminal", Icon::lucide(&[Shape::Path("M12 19h8"), Shape::Path("m4 17 6-6-6-6")])),
    ("bug", super::BUG),
    ("wallet", Icon::lucide(&[Shape::Path("M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1"), Shape::Path("M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4")])),
    ("shopping-cart", Icon::lucide(&[Shape::Path("m2.05 2.05 1.099-.028a1 1 0 0 1 1.008.815l2.69 14.347A1 1 0 0 0 7.83 18H18"), Shape::Path("M4.563 5h16.435a1 1 0 0 1 .981 1.204l-1.026 6.226A2 2 0 0 1 18.962 14H6.25"), Shape::Circle { cx: 18.0, cy: 20.0, r: 2.0 }, Shape::Circle { cx: 8.0, cy: 20.0, r: 2.0 }])),
    ("coffee", Icon::lucide(&[Shape::Path("M10 2v2"), Shape::Path("M14 2v2"), Shape::Path("M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"), Shape::Path("M6 2v2")])),
    ("leaf", Icon::lucide(&[Shape::Path("M11 20a10 10 0 0 0 10-10 25.9 25.9 0 0 0-1.04-7.281 1 1 0 0 0-1.755-.325C15.833 5.5 13 5.5 9.8 6.1A7 7 0 0 0 11 20"), Shape::Path("M2 21a5 5 0 0 1 2.911-4.544C7.613 15.212 8.351 15.24 11 13")])),
];

pub fn find(name: &str) -> Option<Icon> {
    MARKS.iter().find(|(known, _)| *known == name).map(|(_, icon)| *icon)
}
