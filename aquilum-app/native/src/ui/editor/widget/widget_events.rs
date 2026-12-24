use masonry::core::{EventCtx, PointerButtonEvent, PointerEvent, PointerUpdate, PropertiesMut, TextEvent, UpdateCtx};
use crate::ui::editor::TextAction;
use crate::ui::keymap::pointer;
use super::Kind;
use super::paste;
use super::TextEditor;

const BLINK_HALF: std::time::Duration = std::time::Duration::from_millis(500);

impl TextEditor {
    pub(super) fn restart_blink(&mut self, ctx: &mut EventCtx<'_>) {
        self.reset_blink();
        ctx.request_anim_frame();
    }

    pub(super) fn reset_blink(&mut self) {
        self.blink_start = std::time::Instant::now();
        self.caret_visible = true;
    }

    pub(super) fn do_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        self.tip.anim_frame(ctx, &self.tip_text);
        if self.doc.next_frame() {
            ctx.request_compose();
        }
        let (changed, busy) = self.videos.tick();
        let media = self.media_tick(ctx, interval);
        if changed {
            ctx.request_post_paint();
        }
        if busy {
            ctx.request_anim_frame();
        }
        let flash = crate::ui::flash::Flash::tick(&mut self.flash, ctx);
        if self.copied.is_some_and(|(_, at)| at.elapsed() >= super::code::COPIED) {
            self.copied = None;
            ctx.request_render();
        }
        let settle = self.settle_menu(|shown| ctx.submit_action::<TextAction>(shown));
        let next = self.copied.map(|(_, at)| at + super::code::COPIED).into_iter().chain(settle).chain(flash).chain(media).min();
        if !(ctx.is_window_focused() && ctx.is_focus_target()) {
            if let Some(at) = next {
                crate::ui::timer::wake(ctx.widget_id(), at);
            }
            return;
        }
        let halves = self.blink_start.elapsed().as_millis() / BLINK_HALF.as_millis();
        let visible = halves % 2 == 0;
        if visible != self.caret_visible {
            self.caret_visible = visible;
            ctx.request_post_paint();
        }
        let blink = self.blink_start + BLINK_HALF * (halves as u32 + 1);
        crate::ui::timer::wake(ctx.widget_id(), next.map_or(blink, |at| at.min(blink)));
    }

    pub(super) fn do_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if ctx.target() != ctx.widget_id() && !matches!(event, PointerEvent::Scroll(_)) {
            return self.cell_pointer(ctx, event);
        }
        if !self.laid_out() || self.compose.is_some() {
            return;
        }
        if let PointerEvent::Move(update) = event {
            self.hover_text(ctx, ctx.local_position(update.current.position));
        }
        self.tip.pointer(ctx, event);
        #[cfg(target_os = "linux")]
        if self.paste_primary(ctx, event) {
            return;
        }
        if let PointerEvent::Down(_) = event {
            self.close_suggest();
            self.close_menu(|closed| ctx.submit_action::<TextAction>(closed));
            if self.grips.off() {
                ctx.request_compose();
            }
        }
        match event {
            PointerEvent::Down(PointerButtonEvent { button, state, pointer: device }) if pointer::press(*button) => {
                let point = ctx.local_position(state.position);
                let new_tab = pointer::new_tab(state.modifiers);
                if self.grab_grip(ctx, point)
                    || self.table_press(ctx, point, crate::ui::keymap::extend(state.modifiers), new_tab, state.count == 0)
                    || self.media_press(ctx, point, state.count, pointer::reach(device.pointer_type))
                    || self.copy_press(ctx, point)
                    || self.bar_press(ctx, point)
                    || self.card_click(ctx, point, new_tab)
                    || self.toggle_task(ctx, point)
                    || self.open_link(ctx, point, new_tab)
                {
                    return;
                }
                if pointer::add_cursor(state.modifiers) {
                    let (offset, _) = self.hit(point);
                    self.add_cursor_at(offset);
                } else {
                    let extend = crate::ui::keymap::extend(state.modifiers);
                    if !extend {
                        self.clear_extra_cursors();
                        self.hold_pressed(point);
                    }
                    self.select_at(point, state.count, extend);
                    self.menu = super::menu::Menu::Pressed(state.count);
                }
                ctx.request_focus();
                ctx.capture_pointer();
                self.restart_blink(ctx);
                self.refresh(ctx);
            }
            PointerEvent::Move(PointerUpdate { current, pointer: device, .. }) => {
                let point = ctx.local_position(current.position);
                if self.media_move(ctx, point, pointer::reach(device.pointer_type)) || self.table_move(ctx, point, !current.buttons.is_empty(), device.pointer_type) || self.bar_drag(ctx, point) {
                    ctx.set_handled();
                    return;
                }
                if !ctx.is_active() || self.table_active() {
                    return;
                }
                self.drag_at = Some(ctx.window_transform() * point);
                if self.drag_select(point) {
                    self.refresh(ctx);
                }
            }
            PointerEvent::Down(PointerButtonEvent { button, state, pointer: device }) if pointer::context(*button) => {
                self.context_press(ctx, ctx.local_position(state.position), pointer::reach(device.pointer_type));
            }
            PointerEvent::Up(_) | PointerEvent::Cancel(_) => {
                self.drag_at = None;
                self.media_release(ctx);
                self.table_release(ctx);
                self.bar_release();
                let up = match event {
                    PointerEvent::Up(up) => Some((ctx.local_position(up.state.position), up.pointer.pointer_type)),
                    _ => None,
                };
                self.release_grips(ctx, up.map(|(_, pointer)| pointer));
                #[cfg(target_os = "linux")]
                self.select_primary();
                self.release_menu(ctx, up);
            }
            PointerEvent::Scroll(scroll) => {
                let point = ctx.local_position(scroll.state.position);
                let d = crate::ui::scroll::pixels(&scroll.delta, ctx.scale_factor(), ctx.content_box().width());
                let dx = crate::ui::scroll::sideways(d, pointer::sideways(scroll.state.modifiers));
                if dx != 0.0 && (self.table_scroll(ctx, point, -dx, scroll.pointer.pointer_type) || self.block_scroll(ctx, point, -dx)) {
                    ctx.set_handled();
                }
            }
            _ => {}
        }
    }

    pub(super) fn do_text_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &TextEvent) {
        if ctx.target() != ctx.widget_id() {
            return self.cell_key(ctx, event);
        }
        self.restart_blink(ctx);
        if self.menu_text(ctx, event) {
            return;
        }
        if !matches!(event, TextEvent::WindowFocusChange(_)) {
            self.include_caret();
        }
        match event {
            TextEvent::Keyboard(key) if self.laid_out() => {
                if !self.media_key(ctx, key) && !self.table_key(ctx, key) {
                    self.keyboard(ctx, key);
                }
            }
            TextEvent::Ime(ime) => self.ime(ctx, ime),
            TextEvent::ClipboardPaste(text) => {
                let text = aquilum_core::files::document::normalize_line_endings(text.clone());
                let separated = paste::separate_pasted_frontmatter(&text);
                let pasted = self.pasted_items(&separated).map_or(separated, std::borrow::Cow::Owned);
                if !self.paste_link(ctx.widget_id(), &pasted) {
                    self.insert(&pasted, Kind::Other);
                }
                ctx.set_handled();
                self.changed(ctx);
            }
            TextEvent::WindowFocusChange(_) => ctx.request_render(),
            _ => {}
        }
    }
}
