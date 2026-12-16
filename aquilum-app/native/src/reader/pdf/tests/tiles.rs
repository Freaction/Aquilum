use super::*;

#[test]
fn zoomed_pages_are_cut_into_tiles_and_paper_is_opaque() {
    let (_dir, mut s, rx) = opened(Target::Start, false);
    assert_eq!(s.pixel(Point::new(10.0, 10.0)), Some([255, 0, 0, 255]));
    assert_eq!(s.pixel(Point::new(10.0, 150.0)), Some([255, 255, 255, 255]), "unpainted PDF paper must be opaque white");
    let anchor = Point::new(80.0, 70.0);
    for _ in 0..20 {
        let before = s.view().transform().inverse() * anchor;
        s.zoom(1.2, anchor);
        assert!((before - s.view().transform().inverse() * anchor).hypot() < 1e-8, "pinch anchor moved");
        assert_eq!(s.holes(), 0, "zoom discarded a part of the page");
    }
    wait(&mut s, &rx, Session::ready);
    assert!(s.frames.iter().all(|f| f.tile.width <= 2048 && f.tile.height <= 2048), "zoom allocated a whole page");
    s.ensure(Size::new(20_000.0, 10_000.0), false, 4.0);
    assert!(s.size.area() * s.dpi * s.dpi <= 4_200_000.0);
}

#[test]
fn tiles_cover_a_page_without_gaps_and_overlaps() {
    let sheets = Sheets::stack(vec![Size::new(600.0, 900.0), Size::new(1.0, 5000.0)]).unwrap();
    for page in [0, 1] {
        for scale in [0.01, 0.37, 1.0, 3.413, 3.42, 16.0] {
            let full = (sheets.size(page) * scale).ceil();
            let tiles: Vec<Tile> = sheets.tiles(page, scale, sheets.size(page).to_rect()).collect();
            let area: f64 = tiles.iter().map(|t| f64::from(t.pixels())).sum();
            assert_eq!(area, full.area(), "page {page}, scale {scale}");
            assert_eq!(tiles.iter().map(|t| t.x + u32::from(t.width)).max(), Some(full.width as u32));
            assert_eq!(tiles.iter().map(|t| t.y + u32::from(t.height)).max(), Some(full.height as u32));
        }
    }
}

#[test]
fn panning_a_zoomed_page_in_any_direction_draws_nothing_again() {
    for ribbon in [false, true] {
        let (_dir, mut s, rx) = opened(Target::Start, ribbon);
        s.zoom(3.0, Point::new(120.0, 90.0));
        wait(&mut s, &rx, Session::complete);
        let before: Vec<u64> = s.frames.iter().map(|f| f.image.image.data.id()).collect();
        for delta in [(-7.0, 0.0), (-50.0, -3.0), (9.0, 4.0), (30.0, -2.0)] {
            assert!(s.pan(delta.into()));
            assert!(s.ready(), "a pan by {delta:?} asked for the same pixels again");
            assert_eq!(s.holes(), 0);
        }
        let after: Vec<u64> = s.frames.iter().map(|f| f.image.image.data.id()).collect();
        assert!(before.iter().filter(|id| after.contains(id)).count() > 1);
    }
}

#[test]
fn zooming_out_and_panning_before_the_new_scale_is_drawn_leaves_no_holes() {
    for ribbon in [false, true] {
        let (_dir, mut s, rx) = opened(Target::Start, ribbon);
        wait(&mut s, &rx, Session::complete);
        s.zoom(12.0, Point::new(120.0, 90.0));
        wait(&mut s, &rx, Session::complete);
        for step in 0..12 {
            s.zoom(0.83, Point::new(200.0, 30.0));
            s.pan(Vec2::new(-11.0, 13.0));
            assert_eq!(s.holes(), 0, "step {step}, ribbon {ribbon}");
        }
    }
}

#[test]
fn zooming_and_scrolling_keep_a_bounded_number_of_pixel_buffers_and_trim_frees_them() {
    for ribbon in [false, true] {
        let (_dir, mut s, rx) = opened(Target::Start, ribbon);
        let mut seen = std::collections::HashSet::new();
        let alive = |seen: &std::collections::HashSet<u64>| seen.iter().filter(|id| crate::render::pixels_alive(**id)).count();
        for step in 0..120 {
            match step % 6 {
                0 => drop(s.zoom(1.5, Point::new(120.0, 90.0))),
                3 => drop(s.zoom(1.0 / 1.5, Point::new(60.0, 40.0))),
                5 => drop(s.turn(step % 4 == 1)),
                _ => drop(s.pan(Vec2::new(-7.0, if step % 36 < 18 { -90.0 } else { 90.0 }))),
            }
            if step % 3 == 0 {
                wait(&mut s, &rx, Session::ready);
            } else {
                s.poll();
            }
            s.ensure(Size::new(240.0, 180.0), ribbon, 2.0);
            seen.extend(s.frames.iter().map(|f| f.image.image.data.id()));
            let held: u32 = s.frames.iter().map(|f| f.tile.pixels()).sum();
            assert!(held <= 28 << 20, "step {step}: {held} pixels are held");
            assert!(alive(&seen) <= s.frames.len(), "step {step}: {} buffers are alive for {} frames", alive(&seen), s.frames.len());
        }
        wait(&mut s, &rx, Session::complete);
        s.ensure(Size::new(240.0, 180.0), ribbon, 2.0);
        assert!(s.frames.iter().all(|f| s.wanted.contains(&f.tile)), "the old scale is still in memory");
        seen.extend(s.frames.iter().map(|f| f.image.image.data.id()));
        assert!(seen.len() > 20);
        s.trim();
        let deadline = Instant::now() + Duration::from_secs(5);
        while alive(&seen) > 0 {
            assert!(Instant::now() < deadline, "{} buffers outlived the trim", alive(&seen));
            std::thread::yield_now();
        }
    }
}
