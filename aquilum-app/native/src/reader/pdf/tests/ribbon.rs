use super::*;

const VIEW: Size = Size::new(240.0, 180.0);

fn ribbon() -> (tempfile::TempDir, Session, mpsc::Receiver<()>) {
    opened(Target::Start, true)
}

fn place(s: &Session) -> (usize, f64) {
    (s.position.page, s.position.y)
}

#[test]
fn pages_stack_under_each_other_with_one_gap_and_share_the_center_line() {
    let sheets = Sheets::stack(vec![Size::new(600.0, 900.0), Size::new(900.0, 600.0), Size::new(600.0, 900.0)]).unwrap();
    assert_eq!(sheets.surface(0, true), Size::new(900.0, 2424.0));
    assert_eq!(sheets.surface(1, false), Size::new(900.0, 600.0));
    assert_eq!([0, 1, 2].map(|page| sheets.top(page, true)), [0.0, 912.0, 1524.0]);
    for (y, page) in [(-5.0, 0), (0.0, 0), (899.0, 0), (905.0, 0), (912.0, 1), (1523.0, 1), (1524.0, 2), (9000.0, 2)] {
        assert_eq!(sheets.at(y), page, "{y}");
    }
    let view = View { page: 0, ribbon: true, scale: 0.1, origin: Vec2::ZERO, size: Size::new(90.0, 300.0), dpi: 1.0 };
    let centers: Vec<f64> = sheets.shown(view).map(|(page, place)| place.transform_rect_bbox(sheets.size(page).to_rect()).center().x).collect();
    assert_eq!(centers.len(), 3);
    assert!(centers.iter().all(|x| (x - 45.0).abs() < 1e-9), "{centers:?}");
}

#[test]
fn unusable_page_sizes_are_rejected_instead_of_breaking_the_ribbon() {
    for sizes in [vec![], vec![Size::ZERO], vec![Size::new(600.0, 900.0), Size::new(0.0, 900.0)], vec![Size::new(f64::NAN, 900.0)], vec![Size::new(f64::INFINITY, 900.0)]] {
        assert!(Sheets::stack(sizes.clone()).is_none(), "{sizes:?}");
    }
}

#[test]
fn scrolling_runs_through_pages_and_comes_back_to_the_same_place() {
    let (_dir, mut s, _) = ribbon();
    let (start, scale) = (s.location().unwrap(), s.scale());
    let mut seen = vec![s.position.page];
    let mut moved = 0;
    while s.pan(Vec2::new(0.0, -10.0)) {
        assert_eq!(s.scale(), scale, "the scale jumps between pages of different width");
        seen.push(s.position.page);
        moved += 1;
        assert!(moved < 1000);
    }
    seen.dedup();
    assert_eq!(seen, [0, 1, 2]);
    assert_eq!((s.current(), s.location().unwrap().1), (3, 1.0), "the end of the ribbon is not the last page");
    assert!((s.pages().last().unwrap().0.y1 - VIEW.height).abs() <= 0.5, "the last page does not stop at the bottom edge");
    while s.pan(Vec2::new(0.0, 10.0)) {}
    assert_eq!(s.location().unwrap(), start);
    assert!(!s.pan(Vec2::new(f64::NAN, 1.0)) && !s.pan(Vec2::ZERO));
}

#[test]
fn page_buttons_jump_between_page_tops_and_keys_move_by_a_screen() {
    let (_dir, mut s, _) = ribbon();
    assert!(!s.turn(false) && !s.step(false));
    assert!(s.turn(true));
    assert_eq!(place(&s), (1, 0.0));
    s.pan(Vec2::new(0.0, -30.0));
    assert!(s.turn(false));
    assert_eq!(place(&s), (1, 0.0), "going back from the middle must show the top of the same page");
    assert!(s.turn(false));
    assert_eq!(place(&s), (0, 0.0));
    assert!(s.step(true));
    assert!((s.position.y * s.scale() - VIEW.height * 0.9).abs() < 1e-6);
    assert!(s.step(false) && place(&s) == (0, 0.0));
    while s.turn(true) {}
    assert_eq!(place(&s), (2, 0.0));
    while s.step(true) {}
    assert_eq!(s.current(), 3);
    assert!(!s.turn(true));
}

#[test]
fn zoom_keeps_the_point_under_the_pointer_on_any_page() {
    let (_dir, mut s, _) = ribbon();
    s.turn(true);
    for anchor in [Point::new(80.0, 20.0), Point::new(200.0, 170.0)] {
        let before = s.view().transform().inverse() * anchor;
        assert!(s.zoom(1.7, anchor));
        let after = s.view().transform().inverse() * anchor;
        assert!((before - after).hypot() < 1e-6, "{before:?} {after:?}");
    }
    assert!(!s.zoom(0.0, Point::ZERO) && !s.zoom(f64::INFINITY, Point::ZERO));
}

#[test]
fn the_place_survives_reopening_and_switching_between_pages_and_ribbon() {
    let (_dir, mut s, _) = ribbon();
    s.turn(true);
    s.zoom(3.0, Point::new(120.0, 90.0));
    s.pan(Vec2::new(-13.7, -41.3));
    let position = s.location().unwrap().0;
    let (_dir2, restored, _) = opened(Target::Cfi(position.clone()), true);
    assert_eq!(restored.location().unwrap().0, position);
    assert_eq!(restored.view(), s.view());
    let page = s.position.page;
    s.ensure(VIEW, false, 2.0);
    assert_eq!((s.position.page, s.pages().count()), (page, 1));
    s.ensure(VIEW, true, 2.0);
    assert_eq!(s.position.page, page);
}

#[test]
fn scrolling_across_rotated_pages_reuses_the_prefetched_tiles() {
    let (_dir, mut s, rx) = ribbon();
    wait(&mut s, &rx, Session::complete);
    let scale = s.scale();
    s.pan(Vec2::new(0.0, -820.0 * scale));
    assert!(s.ready(), "the next page was not prefetched");
    let rects: Vec<Rect> = s.pages().map(|(page, _)| page).collect();
    assert_eq!(rects.len(), 2);
    let pixel = |x: f64, y: f64| s.pixel(Point::new(x, y)).unwrap();
    assert_eq!(pixel(rects[0].center().x, rects[0].y1 - 4.0), [0, 0, 255, 255], "the bottom of the first page is missing");
    assert_eq!(pixel(rects[1].x0 + 4.0, rects[1].y0 + 10.0), [0, 0, 255, 255], "the turned second page is missing");
    assert_eq!(pixel(rects[1].x1 - 4.0, rects[1].y0 + 10.0), [255, 0, 0, 255]);
}

#[test]
fn tiles_stay_on_whole_pixels_at_fractional_dpi() {
    let (_dir, mut s, rx) = ribbon();
    s.ensure(VIEW, true, 1.375);
    for delta in [0.0, -102.3, -31.7, -55.1] {
        s.pan(Vec2::new(0.0, delta));
        wait(&mut s, &rx, Session::ready);
        for (_, images) in s.pages() {
            for (_, place) in images {
                let at = place.translation() * s.dpi;
                assert!((at.x - at.x.round()).abs() < 1e-6 && (at.y - at.y.round()).abs() < 1e-6, "{at:?}");
                assert!((place.as_coeffs()[0] * s.dpi - 1.0).abs() < 1e-9);
            }
        }
    }
}

#[test]
#[ignore = "set AQUILUM_PDF_FIXTURE to a local PDF"]
fn real_pdf_ribbon_frame_times() {
    let path = std::path::PathBuf::from(std::env::var_os("AQUILUM_PDF_FIXTURE").expect("PDF fixture path"));
    let pdf = hayro::hayro_syntax::Pdf::new(std::fs::read(&path).unwrap()).unwrap();
    let sheets = Sheets::of(&pdf).unwrap();
    for (name, size, dpi) in [("desktop", Size::new(1100.0, 900.0), 1.75), ("phone", Size::new(412.0, 800.0), 2.6)] {
        let mut canvas = worker::Canvas::new();
        let mut times: Vec<f64> = (0..60)
            .map(|step| {
                let page = step % sheets.count();
                let scale = size.width / sheets.surface(0, true).width * dpi;
                let tile = sheets.tiles(page, scale, sheets.size(page).to_rect()).next().unwrap();
                let from = Instant::now();
                canvas.draw(&pdf, tile);
                from.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{name}: median {:.1} ms, p95 {:.1} ms, max {:.1} ms", times[30], times[56], times[59]);
    }
}
