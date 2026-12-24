#[test]
#[ignore]
fn plays_a_real_file() {
    let path = std::path::PathBuf::from(std::env::var("AQ_VIDEO").unwrap());
    assert!(super::toggle(&path, super::Memory::default), "движок не открылся");
    assert!(super::state(&path).unwrap().playing);
    super::toggle(&path, super::Memory::default);
    assert!(!super::state(&path).unwrap().playing);
    super::toggle(&path, super::Memory::default);
    assert!(super::state(&path).unwrap().playing);
    let mut owned = super::Owned::default();
    owned.add(path.clone());
    let mut frames = 0;
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        let (changed, _) = owned.tick();
        if changed && super::state(&path).and_then(|s| s.frame).is_some() {
            frames += 1;
        }
    }
    let state = super::state(&path).unwrap();
    eprintln!("кадров {frames}, позиция {:.2} из {:.2}, играет {}", state.position, state.duration, state.playing);
    assert!(frames > 0);
    super::toggle(&path, super::Memory::default);
    super::seek(&path, 0.5);
    let aim = state.duration * 0.5;
    assert_eq!(super::state(&path).unwrap().position, aim, "бегунок встаёт на место щелчка сразу");
    assert!(owned.tick().1, "пока кадр не пришёл, тики продолжаются и на паузе");
    while owned.tick().1 {
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let landed = super::state(&path).unwrap().position;
    eprintln!("цель {aim:.2}, встал на {landed:.2}");
    assert!((landed - aim).abs() < 0.5, "перемотка точная, а не к опорному кадру");
}
