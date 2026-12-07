use super::*;
use crate::ui::reader::ReaderView;

fn place(h: &Harness) -> String {
    reading(h, |view| view.position()).unwrap().1
}

fn select(h: &mut Harness, index: usize) {
    let id = h.app.tabs.tabs()[index].id;
    h.app.tabs.select(id);
    h.app.show_active(&mut h.root);
    h.deliver();
}

#[test]
fn the_book_reads_in_its_own_tab_and_comes_back_to_the_same_place() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    h.open(page.clone());
    open_book(&mut h, &file, Some(&page));
    assert_eq!(h.app.tabs.tabs().len(), 2, "книга открылась не во вкладке рядом со страницей");
    assert_eq!(h.app.tabs.active().label(), "книга", "вкладка книги названа не по книге");
    assert_ne!(h.app.tabs.tabs()[0].label(), h.app.tabs.tabs()[1].label(), "вкладки страницы и книги называются одинаково");
    turn_pages(&mut h, 7);
    let here = place(&h);
    select(&mut h, 0);
    assert!(!h.reader(), "читалка осталась в памяти за другой вкладкой");
    assert_eq!(saved_place(&h, &file), Some(here.clone()), "уход с вкладки не записал место книги");
    select(&mut h, 1);
    assert_eq!(place(&h), here, "вкладка книги открылась не там, где читали");
    open_book(&mut h, &file, Some(&page));
    assert_eq!(h.app.tabs.tabs().len(), 2, "повторное «Читать» открыло вторую вкладку той же книги");
}

#[test]
fn a_moving_side_panel_reflows_the_book_once_and_keeps_the_place() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    turn_pages(&mut h, 7);
    let (here, wide) = (place(&h), reading(&h, ReaderView::laid_width));
    let toggle = h.app.chrome.as_ref().unwrap().toggle_sidebar;
    for _ in 0..2 {
        let before = reading(&h, ReaderView::laid_width);
        h.act(toggle, crate::ui::widgets::Pressed);
        for _ in 0..30 {
            h.anim(std::time::Duration::from_millis(16));
        }
        let _ = h.root.redraw();
        let shown = spot(&h, 1.0, 0.0).0 - spot(&h, 0.0, 0.0).0;
        assert_ne!(shown, before, "панель не сдвинулась");
        assert_eq!(reading(&h, ReaderView::laid_width), before, "книга перевёрстывалась на каждом кадре сдвига панели");
        std::thread::sleep(std::time::Duration::from_millis(150));
        crate::ui::timer::fire(&mut h.root, std::time::Instant::now());
        h.anim(std::time::Duration::from_millis(16));
        h.deliver();
        assert_eq!(reading(&h, ReaderView::laid_width), shown, "книга не перевёрсталась под новую ширину");
    }
    assert_eq!(reading(&h, ReaderView::laid_width), wide);
    settle_position(&mut h);
    assert_eq!(place(&h), here, "сдвиг панели туда и обратно увёл с места чтения");
}
