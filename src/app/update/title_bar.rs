//! The app's own title bar over the ribbon: moving, maximizing, minimizing
//! and closing the main window, and resizing it from its edges.

use iced::Task;

use crate::app::{Message, OpenCADStudio};
use crate::ui::title_bar::{DoubleClick, TitleBarMsg};

impl OpenCADStudio {
    pub(in crate::app) fn on_title_bar(&mut self, msg: TitleBarMsg) -> Task<Message> {
        let Some(id) = self.main_window else {
            return Task::none();
        };
        match msg {
            TitleBarMsg::Press => {
                self.title_bar_pressed = true;
                Task::none()
            }
            // The first move of a press hands the drag to the system, which
            // also snaps the window to the screen's edges.
            TitleBarMsg::Move if self.title_bar_pressed => {
                self.title_bar_pressed = false;
                iced::window::drag(id)
            }
            TitleBarMsg::Move => Task::none(),
            TitleBarMsg::Release => {
                self.title_bar_pressed = false;
                Task::none()
            }
            TitleBarMsg::DoubleClick => {
                self.title_bar_pressed = false;
                match crate::ui::title_bar::double_click() {
                    DoubleClick::Maximize => self.on_title_bar(TitleBarMsg::ToggleMaximize),
                    DoubleClick::Minimize => iced::window::minimize(id, true),
                    DoubleClick::Nothing => Task::none(),
                }
            }
            TitleBarMsg::ToggleMaximize => {
                self.title_bar_pressed = false;
                self.main_maximized = !self.main_maximized;
                iced::window::toggle_maximize(id)
            }
            TitleBarMsg::Minimize => iced::window::minimize(id, true),
            // As the system's ✕: unsaved drawings are asked about first.
            TitleBarMsg::Close => self.update(Message::WindowCloseRequested(id)),
            TitleBarMsg::Resize(direction) => iced::window::drag_resize(id, direction),
            TitleBarMsg::Maximized(maximized) => {
                self.main_maximized = maximized;
                Task::none()
            }
        }
    }

    /// Title-bar actions for a detached drawing window (`Detached::Document(tab_id)`).
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn on_doc_window_title_bar(
        &mut self,
        tab_id: u64,
        msg: TitleBarMsg,
    ) -> Task<Message> {
        let Some(id) = self.doc_window_id(tab_id) else {
            return Task::none();
        };
        match msg {
            TitleBarMsg::Press => {
                if let Some(w) = self.os_windows.iter_mut().find(|w| w.id == id) {
                    w.title_bar_pressed = true;
                }
                Task::none()
            }
            TitleBarMsg::Move => {
                let pressed = self
                    .os_windows
                    .iter_mut()
                    .find(|w| w.id == id)
                    .is_some_and(|w| {
                        let was = w.title_bar_pressed;
                        w.title_bar_pressed = false;
                        was
                    });
                if !pressed {
                    return Task::none();
                }
                // On Wayland with xdg-toplevel-drag-v1, dragging the single
                // title bar moves/snaps the window AND lets dropping onto the
                // main tab bar re-dock it in one unified gesture.
                if self.wayland_toplevel_drag {
                    return self.start_wayland_doc_window_drag(tab_id);
                }
                iced::window::drag(id)
            }
            TitleBarMsg::Release => {
                if let Some(w) = self.os_windows.iter_mut().find(|w| w.id == id) {
                    w.title_bar_pressed = false;
                }
                Task::none()
            }
            TitleBarMsg::DoubleClick => {
                if let Some(w) = self.os_windows.iter_mut().find(|w| w.id == id) {
                    w.title_bar_pressed = false;
                }
                match crate::ui::title_bar::double_click() {
                    DoubleClick::Maximize => {
                        self.on_doc_window_title_bar(tab_id, TitleBarMsg::ToggleMaximize)
                    }
                    DoubleClick::Minimize => iced::window::minimize(id, true),
                    DoubleClick::Nothing => Task::none(),
                }
            }
            TitleBarMsg::ToggleMaximize => {
                if let Some(w) = self.os_windows.iter_mut().find(|w| w.id == id) {
                    w.title_bar_pressed = false;
                    w.maximized = !w.maximized;
                }
                iced::window::toggle_maximize(id)
            }
            TitleBarMsg::Minimize => iced::window::minimize(id, true),
            TitleBarMsg::Close => self.update(Message::TabClose(tab_id)),
            TitleBarMsg::Resize(direction) => iced::window::drag_resize(id, direction),
            TitleBarMsg::Maximized(maximized) => {
                if let Some(w) = self.os_windows.iter_mut().find(|w| w.id == id) {
                    w.maximized = maximized;
                }
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::window::options::OptionsMsg;
    use crate::app::{Message, OpenCADStudio};
    use crate::ui::title_bar::TitleBarMsg;

    fn app() -> OpenCADStudio {
        let mut app = OpenCADStudio::new_for_test();
        app.main_window = Some(iced::window::Id::unique());
        // As in the app, where the ribbon reads it from `title_bar::drawn`.
        app.ribbon.set_in_title_bar(app.draws_title_bar());
        app
    }

    #[test]
    fn the_window_frame_builds_under_a_dialog_and_maximized() {
        let mut app = app();
        for maximized in [true, false] {
            app.main_maximized = maximized;
            std::hint::black_box(app.view_main());
            let _ = app.update_root(Message::Options(OptionsMsg::Open));
            std::hint::black_box(app.view_main());
            let _ = app.update_root(Message::Options(OptionsMsg::CloseDiscard));
        }
        // The toolbar below the ribbon and the menus in the title bar.
        app.show_menu_bar = true;
        app.menu_bar_position = crate::app::settings::MenuBarPosition::TitleBar;
        let mut layout = app.ribbon.layout().clone();
        layout.qat_position = crate::ui::ribbon::QatPosition::BelowRibbon;
        app.ribbon.set_layout(layout);
        std::hint::black_box(app.view_main());
        // A clean screen with the menu bar keeps the title bar on top.
        app.clean_screen = true;
        app.show_menu_bar = true;
        std::hint::black_box(app.view_main());
    }

    #[test]
    fn a_press_moves_the_window_on_its_first_move_only() {
        let mut app = app();
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::Press));
        assert!(app.title_bar_pressed);
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::Move));
        assert!(!app.title_bar_pressed, "the drag went to the system");
        // A press that ends, or leaves the bar, moves nothing later.
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::Press));
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::Release));
        assert!(!app.title_bar_pressed);
    }

    #[test]
    fn the_maximize_button_follows_the_window() {
        let mut app = app();
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::Maximized(false)));
        assert!(!app.main_maximized);
        let _ = app.update_root(Message::TitleBar(TitleBarMsg::ToggleMaximize));
        assert!(app.main_maximized);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn detached_document_custom_title_bar_moves_maximizes_and_renders() {
        let mut app = app();
        let _ = app.update_root(Message::TabNew);
        let _ = app.update_root(Message::TabNew);
        let tab_id = app.tabs[app.active_tab].id;
        let _ = app.update_root(Message::TabDetach(tab_id));
        let doc_win = app.doc_window_id(tab_id).expect("detached doc window");

        assert!(app.os_window_view(doc_win).is_some());
        let _ = app.update_root(Message::DocWindowTitleBar(
            tab_id,
            TitleBarMsg::ToggleMaximize,
        ));
        assert!(app
            .os_windows
            .iter()
            .find(|w| w.id == doc_win)
            .is_some_and(|w| w.maximized));
        assert!(app.os_window_view(doc_win).is_some());

        let _ = app.update_root(Message::DocWindowTitleBar(tab_id, TitleBarMsg::Press));
        assert!(app
            .os_windows
            .iter()
            .find(|w| w.id == doc_win)
            .is_some_and(|w| w.title_bar_pressed));
        let _ = app.update_root(Message::DocWindowTitleBar(tab_id, TitleBarMsg::Move));
        assert!(app
            .os_windows
            .iter()
            .find(|w| w.id == doc_win)
            .is_some_and(|w| !w.title_bar_pressed));
    }
}
