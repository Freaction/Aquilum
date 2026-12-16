use super::*;

mod ribbon;
mod tiles;

use masonry::kurbo::Point;
use std::sync::mpsc;
use std::time::{Duration, Instant};

impl Session {
    pub(crate) fn released(&self) -> bool {
        self.frames.is_empty() && self.wanted.is_empty()
    }

    fn complete(&self) -> bool {
        !self.wanted.is_empty() && self.wanted.iter().all(|tile| self.frames.iter().any(|f| f.tile == *tile))
    }

    fn pixel(&self, at: Point) -> Option<[u8; 4]> {
        let (_, images) = self.pages().find(|(page, _)| page.contains(at))?;
        images.filter_map(|(brush, transform)| {
            let (image, p) = (&brush.image, transform.inverse() * at);
            let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(image.width) && p.y < f64::from(image.height);
            let from = || (p.y as usize * image.width as usize + p.x as usize) * 4;
            inside.then(|| image.data.data()[from()..][..4].try_into().unwrap())
        }).last()
    }

    fn holes(&self) -> usize {
        let points = (1..24).flat_map(|x| (1..18).map(move |y| Point::new(f64::from(x) * 10.0 + 0.3, f64::from(y) * 10.0 + 0.3)));
        points.filter(|at| self.pages().any(|(page, _)| page.inflate(-1.0, -1.0).contains(*at)) && self.pixel(*at).is_none()).count()
    }
}

pub(crate) fn sample_pdf() -> Vec<u8> {
    let content = b"1 0 0 rg 0 600 600 300 re f 0 0 1 rg 0 0 600 300 re f 0 0 0 rg BT /F1 24 Tf 40 450 Td (Aquilum PDF - viewport test) Tj ET";
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".into(), "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into()];
    for rotation in [0, 90, 0] {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 900] /Rotate {rotation} /Resources << /Font << /F1 7 0 R >> >> /Contents 6 0 R >>"));
    }
    objects.push(format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), std::str::from_utf8(content).unwrap()));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    let mut data = b"%PDF-1.7\n".to_vec();
    let mut offsets = vec![0];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(data.len());
        data.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let xref = data.len();
    data.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
    for offset in &offsets[1..] {
        data.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    data.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len()).as_bytes());
    data
}

fn opened(target: Target, ribbon: bool) -> (tempfile::TempDir, Session, mpsc::Receiver<()>) {
    let dir = crate::test_dir::tempdir();
    let path = dir.path().join("book.pdf");
    std::fs::write(&path, sample_pdf()).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut session = Session::open(
        &path,
        target,
        Arc::new(move || {
            let _ = tx.send(());
        }),
    );
    session.ensure(Size::new(240.0, 180.0), ribbon, 2.0);
    wait(&mut session, &rx, |s| s.total() == 3 && s.ready());
    (dir, session, rx)
}

fn wait(s: &mut Session, rx: &mpsc::Receiver<()>, ready: impl Fn(&Session) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        s.poll();
        assert!(s.error.is_none(), "{:?}", s.error);
        if ready(s) {
            return;
        }
        assert!(Instant::now() < deadline, "PDF worker timed out");
        let _ = rx.recv_timeout(Duration::from_millis(50));
    }
}

#[test]
fn restores_page_zoom_and_offset_and_handles_rotated_pages() {
    let (_dir, mut s, _) = opened(Target::Start, false);
    s.turn(true);
    assert_eq!(s.sheets.as_ref().unwrap().size(1), Size::new(900.0, 600.0));
    s.zoom(4.0, Point::new(120.0, 90.0));
    s.pan(Vec2::new(-70.0, -45.0));
    let (position, fraction) = s.location().unwrap();
    assert_eq!(fraction, 2.0 / 3.0);
    let (_dir2, restored, _) = opened(Target::Cfi(position.clone()), false);
    assert_eq!(restored.location().unwrap().0, position);
    assert_eq!(restored.view(), s.view());
}

#[test]
fn reports_invalid_files_without_a_progress_position() {
    let dir = crate::test_dir::tempdir();
    let file = dir.path().join("invalid.pdf");
    std::fs::write(&file, b"not a PDF").unwrap();
    let (tx, rx) = mpsc::channel();
    let mut s = Session::open(
        &file,
        Target::Start,
        Arc::new(move || {
            let _ = tx.send(());
        }),
    );
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    s.poll();
    assert!(s.error.is_some());
    assert!(s.location().is_none());
}

#[test]
fn trim_releases_the_frame_and_does_not_lose_the_reading_position() {
    let (_dir, mut s, rx) = opened(Target::Start, false);
    s.turn(true);
    s.zoom(2.0, Point::new(120.0, 90.0));
    s.pan(Vec2::new(-30.0, -40.0));
    wait(&mut s, &rx, Session::ready);
    let position = s.location().unwrap();
    let at = Point::new(100.3, 80.3);
    let pixel = s.pixel(at).unwrap();
    s.trim();
    assert!(s.released() && s.pixel(at).is_none());
    s.ensure(Size::new(240.0, 180.0), false, 2.0);
    wait(&mut s, &rx, Session::ready);
    assert_eq!(s.location().unwrap(), position);
    assert_eq!(s.pixel(at), Some(pixel));
}

#[test]
#[ignore = "set AQUILUM_PDF_FIXTURE to a local PDF"]
fn real_pdf_viewports_have_opaque_paper_and_match_fresh_buffers() {
    let path = std::path::PathBuf::from(std::env::var_os("AQUILUM_PDF_FIXTURE").expect("PDF fixture path"));
    let (tx, rx) = mpsc::channel();
    let mut s = Session::open(
        &path,
        Target::Start,
        Arc::new(move || {
            let _ = tx.send(());
        }),
    );
    s.ensure(Size::new(800.0, 600.0), false, 1.0);
    wait(&mut s, &rx, Session::ready);
    println!("pages: {}", s.total());
    for index in 0..8 {
        if index == 1 {
            s.turn(true);
        }
        s.zoom(if index % 2 == 0 { 1.4 } else { 1.0 / 1.2 }, Point::new(400.0, 300.0));
        s.pan(Vec2::new(-80.0, -150.0));
        wait(&mut s, &rx, Session::ready);
        let pixels = |s: &Session| s.frames.iter().filter(|f| s.wanted[..s.visible].contains(&f.tile)).map(|f| (f.tile, f.image.image.data.data().to_vec())).collect::<Vec<_>>();
        let drawn = pixels(&s);
        assert!(drawn.iter().all(|(_, data)| data.chunks_exact(4).all(|p| p[3] == 255)), "PDF paper became transparent");
        s.trim();
        s.ensure(Size::new(800.0, 600.0), false, 1.0);
        wait(&mut s, &rx, Session::ready);
        assert!(drawn.iter().all(|old| pixels(&s).contains(old)), "reused pixels differ from a fresh render at step {index}");
    }
}
