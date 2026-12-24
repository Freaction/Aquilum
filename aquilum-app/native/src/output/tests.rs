use super::{Area, History};

#[test]
fn software_canvas_releases_excess_capacity_and_keeps_its_background_cover_audit() {
    let mut pixels = super::Pixels::new();
    pixels.set_background(0xff123456);
    pixels.resize(2048, 1024);
    let capacity = pixels.data.capacity();
    pixels.resize(2048, 900);
    assert_eq!(pixels.data.capacity(), capacity, "small resizes must reuse the allocation");
    pixels.resize(320, 240);
    assert!(pixels.sized(320, 240));
    assert_eq!(pixels.data.capacity(), pixels.data.len());
    let mut target = vec![0; 321 * 240];
    pixels.copy_to(&mut target, 321, Area { x: 0, y: 0, w: 320, h: 240 });
    assert_eq!(target[319], 0xff123456);
    assert_eq!(target[320], 0, "stride padding was overwritten");
    pixels.trim();
    assert_eq!(pixels.data.capacity(), 0);
    assert!(pixels.fresh);
}

#[test]
fn repeated_damage_is_copied_once_scroll_audit() {
    let column = Area { x: 20, y: 40, w: 700, h: 900 };
    let mut history = History::default();
    history.frame(&[column], 0);
    history.frame(&[column], 0);
    let (_, missing) = history.frame(&[column], 3);
    assert_eq!(missing, Some(vec![column]), "the same column was uploaded more than once");
}

#[test]
fn overlapping_damage_keeps_every_changed_pixel_scroll_audit() {
    let mut history = History::default();
    let areas = [Area { x: 10, y: 20, w: 100, h: 200 }, Area { x: 10, y: 120, w: 100, h: 200 }, Area { x: 10, y: 220, w: 100, h: 200 }];
    for area in &areas[..2] { history.frame(&[*area], 0); }
    let (_, missing) = history.frame(&areas[2..], 3);
    assert_eq!(missing, Some(vec![Area { x: 10, y: 20, w: 100, h: 400 }]));
}

#[test]
fn a_window_that_only_gets_what_its_buffer_lacks_always_shows_the_whole_canvas() {
    use super::{Canvas, Pixels, tag};
    const WIDTH: u32 = 30;
    const HEIGHT: u32 = 20;
    const STRIDE: usize = 32;
    let color = |pixel: &u32| pixel & 0x00ff_ffff;
    for count in [1, 2, 3, 4, 6] {
        let mut chain = vec![vec![0u32; STRIDE * HEIGHT as usize]; count];
        let (mut pixels, mut copied) = (Pixels::new(), 0);
        pixels.set_background(0xff00_0000);
        pixels.resize(WIDTH, HEIGHT);
        for frame in 0..40u32 {
            let area = if frame % 20 == 0 { Area { x: 0, y: 0, w: WIDTH, h: HEIGHT } } else { Area { x: frame * 7 % 25, y: frame * 5 % 17, w: 4, h: 3 } };
            pixels.with_target(&mut |target| {
                for (at, pixel) in target.pixels.iter_mut().enumerate() {
                    let (x, y) = (at as u32 % WIDTH, at as u32 / WIDTH);
                    if (area.x..area.x + area.w).contains(&x) && (area.y..area.y + area.h).contains(&y) {
                        *pixel = 0xff00_0000 | (frame + 1) * 0x0001_0305;
                    }
                }
            });
            let window = &mut chain[frame as usize % count];
            if frame == 23 {
                window.fill(0x0012_3456);
            }
            let before = window.clone();
            let age = tag::age(window);
            pixels.show(window, STRIDE, &[area], age);
            copied += window.iter().zip(&before).filter(|(now, was)| now != was).count();
            tag::put(window);
            pixels.fresh = false;
            for (row, line) in window.chunks(STRIDE).enumerate() {
                let canvas = &pixels.data[row * WIDTH as usize..][..WIDTH as usize];
                assert!(line.iter().take(WIDTH as usize).map(color).eq(canvas.iter().map(color)), "буферов {count}, кадр {frame}, строка {row}");
            }
        }
        assert!(count > 4 || copied < 40 * (WIDTH * HEIGHT) as usize / 3, "буферов {count}: скопировано {copied}");
    }
}

#[cfg(target_os = "windows")]
#[test]
fn canvas_capacity_releases_a_large_window_with_hysteresis_scroll_audit() {
    use super::device::capacity;
    assert_eq!(capacity(1000, 4096), 1024);
    assert_eq!(capacity(2000, 2048), 2048);
    assert_eq!(capacity(2100, 2048), 2304);
    assert_eq!(capacity(1100, 2048), 2048, "ordinary resize must not churn textures");
}
