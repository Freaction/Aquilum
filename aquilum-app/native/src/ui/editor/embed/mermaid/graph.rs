use std::collections::HashMap;

use masonry::core::BrushIndex;
use masonry::kurbo::{Circle, Point, Rect, RoundedRect, Vec2};
use mermaid_rs_renderer::{DiagramKind, Direction, Edge, EdgeStyle, Graph, NodeShape};

use super::super::super::markdown::TEXT;
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, ink, vivid};
use super::canvas::{BODY, CAPTION, Canvas, FONT, Label, Pen};
use super::scene::{Placed, Scene, Wire};
use super::shape::{Node, Side};
use super::{arrow, class, hue, layout};
use crate::ui::tokens::size;

const DOT: f64 = 7.0;
const HALO: f64 = 16.0;

pub(super) fn note(canvas: &mut Canvas, r: Rect, text: &str) {
    canvas.shape(RoundedRect::from_rect(r, size::RADIUS_LG), Some(Tone::Panel(Hue::Warning)), None);
    canvas.label(Label { width: r.width(), ..Label::new(r.center(), text, BODY, ink(Hue::Warning)).medium() });
}

fn shade(shape: NodeShape) -> Option<Hue> {
    match shape {
        NodeShape::Text | NodeShape::ForkJoin => None,
        NodeShape::Stadium | NodeShape::Circle | NodeShape::DoubleCircle => Some(Hue::Info),
        NodeShape::Diamond | NodeShape::Hexagon => Some(Hue::Warning),
        NodeShape::Cylinder => Some(Hue::Idea),
        _ => Some(Hue::Accent),
    }
}

fn boxed(n: &Placed) -> bool {
    n.label.lines.iter().any(|l| l.trim() == "---")
}

pub(super) fn draw(graph: &Graph, scene: &Scene, loops: &[Edge], canvas: &mut Canvas) {
    let mindmap = (graph.kind == DiagramKind::Mindmap).then(|| graph.mindmap.nodes.iter().map(|n| (n.id.as_str(), (n.level, hue(n.section.unwrap_or(0))))).collect::<HashMap<_, _>>());
    let tint = |id: &str| mindmap.as_ref().and_then(|m| m.get(id).copied());
    let mut hues: HashMap<&str, Hue> = (scene.nodes.iter().enumerate())
        .filter_map(|(i, (id, n))| tint(id).map(|(_, h)| h).or_else(|| if boxed(n) || graph.kind == DiagramKind::State { Some(hue(graph.node_order.get(id.as_str()).copied().unwrap_or(i))) } else { shade(n.shape) }).map(|h| (id.as_str(), h)))
        .collect();
    for e in &graph.edges {
        for (end, other) in [(&e.from, &e.to), (&e.to, &e.from)] {
            if (end.starts_with("__start_") || end.starts_with("__end_")) && let Some(&h) = hues.get(other.as_str()) {
                hues.insert(end.as_str(), h);
            }
        }
    }
    for (i, frame) in scene.frames.iter().enumerate() {
        let (r, h) = (frame.rect, hue(i));
        canvas.shape(RoundedRect::from_rect(r, size::RADIUS_3XL), Some(Tone::Role(h, Look::Bound)), None);
        let at = Point::new(r.x0 + size::GAP_XL, r.y0 + frame.title.height() / 2.0 + size::GAP_MD);
        canvas.label(Label::block(at, &frame.title, BODY, ink(h)).start(frame.title.width).bold());
    }
    let root = scene.nodes.iter().find(|(id, _)| matches!(tint(id), Some((0, _)))).map_or(0.0, |(_, n)| n.rect.center().x);
    let (nodes, wires, vertical) = prepare(graph, scene, loops);
    arrow::edges(&wires, &nodes, vertical, |w| match (hues.get(w.edge.from.as_str()), hues.get(w.edge.to.as_str()).copied()) {
        (Some(&from), to) => (Tone::Ink(from), to),
        (None, Some(to)) => (Tone::Ink(to), None),
        (None, None) => (Tone::Edge, None),
    }, canvas);
    for (id, n) in scene.nodes.iter().filter(|(_, n)| !n.hidden) {
        let center = n.rect.center();
        let tinted = |h: Hue| (Some(Tone::Panel(h)), Some(Tone::Ink(h)));
        match (tint(id), hues.get(id.as_str())) {
            (Some((0, _)), _) => orb(n, canvas),
            (Some((level, h)), _) if level > 1 => leaf(n, h, root, canvas),
            (_, h) if id.starts_with("__start_") || id.starts_with("__end_") => {
                let h = h.copied().unwrap_or(Hue::Accent);
                canvas.shape(Circle::new(center, DOT), Some(Tone::Role(h, Look::Dot)), None);
            }
            (_, Some(&h)) if boxed(n) => class::draw(n, h, canvas),
            (_, Some(&h)) => plain(n, tinted(h), ink(h), canvas),
            (_, None) if n.shape == NodeShape::ForkJoin => plain(n, (Some(Tone::Edge), None), TEXT, canvas),
            (_, None) => plain(n, (None, None), TEXT, canvas),
        }
    }
    for (r, text) in &scene.notes {
        note(canvas, *r, text);
    }
}

pub(super) fn edge(from: &str, to: &str, label: Option<String>, (start, end): (bool, bool)) -> Edge {
    let (from, to) = (from.to_owned(), to.to_owned());
    let (start_label, end_label, arrow_start_kind, arrow_end_kind, start_decoration, end_decoration) = (None, None, None, None, None, None);
    Edge { from, to, label, start_label, end_label, directed: end, arrow_start: start, arrow_end: end, arrow_start_kind, arrow_end_kind, start_decoration, end_decoration, style: EdgeStyle::Solid }
}

pub(super) fn render(graph: &Graph, canvas: &mut Canvas) {
    if graph.nodes.is_empty() {
        return;
    }
    let scene = layout::lay(graph, &[], 1.0);
    draw(graph, &scene, &[], canvas);
}

pub(super) fn prepare<'a>(graph: &Graph, scene: &'a Scene, loops: &[Edge]) -> (HashMap<&'a str, Node>, Vec<Wire>, bool) {
    let nodes: HashMap<&str, Node> = scene.nodes.iter().map(|(id, n)| (id.as_str(), Node { rect: n.rect, shape: n.shape })).collect();
    let vertical = matches!(graph.direction, Direction::TopDown | Direction::BottomTop);
    let side = if vertical { Side::Right } else { Side::Bottom };
    let looped = loops.iter().filter_map(|e| nodes.get(e.from.as_str()).map(|n| arrow::looped(e, n.rect, side)));
    let wires = scene.wires.iter().cloned().chain(looped).collect();
    (nodes, wires, vertical)
}

fn leaf(n: &Placed, h: Hue, root: f64, canvas: &mut Canvas) {
    let (r, right) = (n.rect, n.rect.center().x > root);
    let (x, y) = (if right { r.x0 } else { r.x1 }, r.center().y);
    canvas.shape(Circle::new((x, y), size::GAP_XS + 0.5), Some(Tone::Role(h, Look::Dot)), None);
    let text = n.label.lines.join(" ");
    let label = Label::new(Point::new(if right { x + size::GAP_LG } else { x - size::GAP_LG }, y), text, CAPTION, TEXT).medium();
    canvas.label(label.beside(if right { 1.0 } else { -1.0 }));
}

fn orb(n: &Placed, canvas: &mut Canvas) {
    let r = n.rect;
    canvas.shadow(RoundedRect::from_rect(r, r.width().min(r.height()) / 2.0), Vec2::ZERO, vivid(Hue::Idea).with_alpha(0.16), HALO);
    if let Some(outline) = (Node { rect: r, shape: n.shape }).outline() {
        canvas.shape(outline, Some(Tone::Role(Hue::Accent, Look::Orb)), None);
    }
    canvas.label(Label::block(r.center(), &n.label, BODY, TEXT).bold());
}

fn plain(n: &Placed, (fill, stroke): (Option<Tone>, Option<Tone>), brush: BrushIndex, canvas: &mut Canvas) {
    let node = Node { rect: n.rect, shape: n.shape };
    let pen = stroke.map(Pen::border);
    if let Some(outline) = node.outline() {
        canvas.shape(outline, fill, pen);
    }
    if let (Some(details), Some(pen)) = (node.details(), pen) {
        canvas.shape(details, None, Some(pen));
    }
    let label = match brush == TEXT {
        true => Label::block(n.rect.center(), &n.label, FONT, brush),
        false => Label::block(n.rect.center(), &n.label, BODY, brush).bold(),
    };
    canvas.label(label);
}
