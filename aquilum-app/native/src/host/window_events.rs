use super::*;

fn masonry_ime(ime: Ime) -> Option<MasonryIme> {
    match ime {
        Ime::Enabled => Some(MasonryIme::Enabled),
        Ime::Disabled => Some(MasonryIme::Disabled),
        Ime::Preedit(text, cursor) => Some(MasonryIme::Preedit(text, cursor)),
        Ime::Commit(text) => Some(MasonryIme::Commit(text)),
        Ime::DeleteSurrounding { before_bytes, after_bytes } => {
            Some(MasonryIme::DeleteSurrounding { before_bytes, after_bytes })
        }
        _ => None,
    }
}

fn masonry_modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::SHIFT, state.contains(ModifiersState::SHIFT));
    modifiers.set(Modifiers::CONTROL, state.contains(ModifiersState::CONTROL));
    modifiers.set(Modifiers::ALT, state.contains(ModifiersState::ALT));
    modifiers.set(Modifiers::META, state.contains(ModifiersState::META));
    modifiers
}

impl Host {
    pub(super) fn on_window_event(&mut self, event_loop: &dyn ActiveEventLoop, event: WindowEvent) {
        let _zone = aq_trace::zone(match &event {
            WindowEvent::RedrawRequested => "WM_PAINT",
            WindowEvent::MouseWheel { .. } => "колесо",
            WindowEvent::PointerMoved { .. } => "указатель",
            _ => "событие окна",
        });
        #[cfg(not(feature = "installed"))]
        if self.args.trace {
            eprintln!("{:>8.1} мс  {event:?}", self.started.elapsed().as_secs_f64() * 1000.0);
        }
        let Some(window) = self.window.clone() else { return };
        #[cfg(target_os = "android")]
        self.ime_inbox();
        if !matches!(event, WindowEvent::PointerMoved { .. } | WindowEvent::RedrawRequested) {
            self.flush_move();
        }
        if let Some(accessibility) = self.accessibility.as_mut() {
            accessibility.window_event(&*window, &event);
        }
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.close(event_loop);
                return;
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::ThemeChanged(theme) => self.system_theme.window(Some(theme)),
            WindowEvent::DragEntered { id, .. } => {
                use winit::data_transfer::TypeHint;
                use winit::event_loop::DndAction;
                let files = event_loop.data_transfer(id).is_ok_and(|data| data.has_type(&TypeHint::UriList));
                let _ = event_loop.set_valid_dnd_actions(id, if files { &[DndAction::Copy] } else { &[] });
            }
            WindowEvent::DragPosition { position, .. } => self.drop_at = position.to_logical::<f64>(self.scale()),
            WindowEvent::DragDropped { id, .. } => {
                let _ = event_loop.fetch_data_transfer(id, &winit::data_transfer::TypeHint::UriList);
            }
            WindowEvent::DataTransferReceived { value, .. } => {
                if let (Ok(paths), Some(root)) = (value.try_as_file_paths(), &mut self.root) {
                    self.app.drop_files(root, &paths, Some(masonry::kurbo::Point::new(self.drop_at.x, self.drop_at.y)));
                }
                self.handle_signals(event_loop);
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                if !occluded {
                    self.full_next = true;
                    self.request_redraw();
                }
            }
            WindowEvent::SurfaceResized(_) if window.is_minimized() == Some(true) => {}
            WindowEvent::SurfaceResized(size) => self.surface_resized(&*window, size),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let scale = scale_factor * self.app.scale();
                if let Some(root) = &mut self.root {
                    ui::rescale(root, scale);
                }
            }
            WindowEvent::Focused(focused) => {
                if focused {
                    window.request_user_attention(None);
                    self.app.window_focused();
                } else {
                    self.app.window_unfocused();
                }
                self.text_event(TextEvent::WindowFocusChange(focused));
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = masonry_modifiers(m.state()),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                #[cfg(target_os = "android")]
                if event.state.is_pressed() {
                    self.finish_word();
                }
                self.keyboard(event)
            }
            WindowEvent::Ime(ime) => {
                let Some(ime) = masonry_ime(ime) else { return };
                self.text_event(TextEvent::Ime(ime));
            }
            WindowEvent::PointerEntered { kind: winit::event::PointerKind::Touch(_), .. } => {}
            WindowEvent::PointerEntered { .. } => { self.pointer_event(PointerEvent::Enter(PRIMARY_MOUSE)); }
            WindowEvent::PointerLeft { kind: winit::event::PointerKind::Touch(finger), .. } => self.touch_left(finger),
            WindowEvent::PointerLeft { .. } => { self.pointer_event(PointerEvent::Leave(PRIMARY_MOUSE)); }
            WindowEvent::PointerMoved { source: winit::event::PointerSource::Touch { finger_id, .. }, position, .. } => self.touch_moved(finger_id, position),
            WindowEvent::PointerMoved { position, .. } => self.pointer_moved(position),
            WindowEvent::PointerButton { button: winit::event::ButtonSource::Touch { finger_id, .. }, state, position, .. } => self.touch_button(finger_id, state, position),
            WindowEvent::PointerButton { state, position, button, .. } => {
                if state == ElementState::Pressed
                    && button.clone().mouse_button() == Some(MouseButton::Left)
                    && let Some(edge) = self.resize_edge
                {
                    let _ = window.drag_resize_window(edge);
                    return;
                }
                self.pointer_button(state, position, button);
            }
            WindowEvent::PinchGesture { delta, .. } => self.pinch(delta),
            WindowEvent::MouseWheel { delta, phase, .. } => {
                self.wheel = self.wheel.next(phase, Instant::now());
                if still(delta) {
                } else if crate::ui::keymap::pointer::zoom(self.modifiers) && !self.app.graph_shown() {
                    let Some(up) = wheel_up(delta) else { return };
                    self.wheel_zoom(up);
                } else if let Some(delta) = self.wheel_delta(delta) {
                    self.scroll(delta);
                }
            }
            _ => {}
        }
        self.handle_signals(event_loop);
    }

    fn surface_resized(&mut self, window: &dyn Window, size: winit::dpi::PhysicalSize<u32>) {
        let maximized = window.is_maximized();
        if let Some(root) = &mut self.root {
            self.app.set_maximized(root, maximized);
            root.handle_window_event(MasonryWindowEvent::Resize(size));
        }
        self.fit_window();
        self.window_state.observe(window);
        self.redraw();
        self.redraw_pending = false;
    }
}

fn still(delta: MouseScrollDelta) -> bool {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => x == 0.0 && y == 0.0,
        MouseScrollDelta::PixelDelta(p) => p.x == 0.0 && p.y == 0.0,
        _ => true,
    }
}

fn wheel_up(delta: MouseScrollDelta) -> Option<bool> {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => Some(y > 0.0),
        MouseScrollDelta::PixelDelta(p) => Some(p.y > 0.0),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn a_trackpad_momentum_is_not_a_new_touch_but_the_next_swipe_is() {
    use super::pointer::Wheel;
    let start = Instant::now();
    let mut wheel = Wheel::Idle;
    let mut touches = |phases: &[(TouchPhase, u64)]| {
        let before = crate::ui::scroll::contact();
        for &(phase, ms) in phases {
            wheel = wheel.next(phase, start + std::time::Duration::from_millis(ms));
        }
        crate::ui::scroll::contact().wrapping_sub(before)
    };
    assert_eq!(touches(&[(TouchPhase::Started, 0), (TouchPhase::Moved, 10), (TouchPhase::Ended, 100)]), 1, "касание пальцами");
    assert_eq!(touches(&[(TouchPhase::Started, 105), (TouchPhase::Moved, 120)]), 0, "инерция macOS посчитана новым касанием");
    assert_eq!(touches(&[(TouchPhase::Ended, 400), (TouchPhase::Started, 401)]), 1, "свайп поверх инерции не начал новый жест");
    assert_eq!(touches(&[(TouchPhase::Ended, 500), (TouchPhase::Started, 900)]), 1, "следующий свайп Wayland не начал новый жест");
}

#[cfg(test)]
#[test]
fn fingers_resting_on_a_touchpad_do_not_scroll() {
    let pixels = |x, y| MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(x, y));
    assert!(still(pixels(0.0, 0.0)), "касание трекпада без движения закрывало меню дерева на macOS");
    assert!(still(MouseScrollDelta::LineDelta(0.0, 0.0)));
    assert!(!still(pixels(0.0, -1.0)));
    assert!(!still(MouseScrollDelta::LineDelta(1.0, 0.0)));
}
