//! Menu of the notification area icon.

use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU,
    MF_BYCOMMAND, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW,
    SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};

use super::{IGNORE_DEVICE, wide, without_access_key};
use crate::app::SavedKeyboard;
use crate::identity::Keyboard;
use crate::layout::Layout;
use crate::settings::Action;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Set(Keyboard, Action),
    Forget(Keyboard),
    ForgetAll,
    ToggleStartup,
    Exit,
}

/// What the menu shows.
pub struct Content {
    pub keyboards: Vec<SavedKeyboard>,
    /// Installed layouts and their names.
    pub layouts: Vec<(Layout, String)>,
    pub starts_with_windows: bool,
}

/// Destroyed with its submenus on drop.
struct Menu {
    handle: HMENU,
    /// The ID of a menu item is its index here plus 1.
    commands: Vec<Command>,
}

impl Menu {
    fn build(content: &Content) -> Self {
        let mut menu = Self {
            handle: unsafe { CreatePopupMenu() },
            commands: Vec::new(),
        };
        let top = menu.handle;
        for saved in &content.keyboards {
            menu.add_keyboard(saved, &content.layouts);
        }
        let mut forget_all = MF_GRAYED;
        if !content.keyboards.is_empty() {
            add_separator(top);
            forget_all = 0;
        }
        menu.add(
            top,
            forget_all,
            "Forget all keyboards...",
            Command::ForgetAll,
        );
        let checked = if content.starts_with_windows {
            MF_CHECKED
        } else {
            0
        };
        menu.add(top, checked, "Start with Windows", Command::ToggleStartup);
        add_separator(top);
        menu.add(top, 0, "Exit", Command::Exit);
        menu
    }

    fn add_keyboard(&mut self, saved: &SavedKeyboard, layouts: &[(Layout, String)]) {
        let submenu = unsafe { CreatePopupMenu() };
        for (layout, name) in layouts {
            self.add_choice(submenu, name, saved, Action::Use(*layout));
        }
        add_separator(submenu);
        self.add_choice(submenu, IGNORE_DEVICE, saved, Action::Ignore);
        let forget = Command::Forget(saved.keyboard.clone());
        self.add(submenu, 0, "Forget this keyboard", forget);

        let mut title = without_access_key(&saved.keyboard.name);
        if !saved.connected {
            title += " (not connected)";
        }
        let title = wide(&title);
        unsafe { AppendMenuW(self.handle, MF_POPUP, submenu as usize, title.as_ptr()) };
    }

    /// Marks the choice if it is the current one.
    fn add_choice(&mut self, menu: HMENU, text: &str, saved: &SavedKeyboard, action: Action) {
        let id = self.add(menu, 0, text, Command::Set(saved.keyboard.clone(), action));
        if saved.action == action {
            unsafe { CheckMenuRadioItem(menu, id, id, id, MF_BYCOMMAND) };
        }
    }

    /// Returns the ID of the new item.
    fn add(&mut self, menu: HMENU, flags: u32, text: &str, command: Command) -> u32 {
        self.commands.push(command);
        let id = self.commands.len();
        let text = wide(&without_access_key(text));
        unsafe { AppendMenuW(menu, MF_STRING | flags, id, text.as_ptr()) };
        id as u32
    }

    fn command(&self, id: i32) -> Option<Command> {
        let index = usize::try_from(id).ok()?.checked_sub(1)?;
        self.commands.get(index).cloned()
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe { DestroyMenu(self.handle) };
    }
}

fn add_separator(menu: HMENU) {
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, null()) };
}

/// Opens the menu at the mouse pointer. None if closed without a choice.
pub fn show(window: HWND, content: &Content) -> Option<Command> {
    let menu = Menu::build(content);
    let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
    let mut cursor = POINT::default();
    let id = unsafe {
        GetCursorPos(&mut cursor);
        // SetForegroundWindow and WM_NULL make the menu close on an outside click.
        SetForegroundWindow(window);
        let id = TrackPopupMenu(menu.handle, flags, cursor.x, cursor.y, 0, window, null());
        PostMessageW(window, WM_NULL, 0, 0);
        id
    };
    menu.command(id)
}

/// Builds and destroys a menu with the real layouts.
#[cfg(test)]
pub fn build_for_test() {
    let keyboard = super::devices::describe("test");
    let layouts: Vec<_> = super::layouts::installed()
        .into_iter()
        .map(|layout| (layout, super::layouts::name(layout)))
        .collect();
    Menu::build(&Content {
        keyboards: vec![SavedKeyboard {
            keyboard,
            action: Action::Ignore,
            connected: true,
        }],
        layouts,
        starts_with_windows: false,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemID, GetMenuState, GetSubMenu, MF_BYPOSITION,
    };

    const EN: Layout = Layout(0x0409_0409);
    const HU: Layout = Layout(0xF018_040E);

    fn saved(action: Action) -> SavedKeyboard {
        SavedKeyboard {
            keyboard: Keyboard {
                id: "a".into(),
                model: "M".into(),
                name: "A & B".into(),
            },
            action,
            connected: true,
        }
    }

    fn menu(keyboards: Vec<SavedKeyboard>) -> Menu {
        Menu::build(&Content {
            keyboards,
            layouts: vec![(EN, "US".into()), (HU, "Hungarian".into())],
            starts_with_windows: false,
        })
    }

    fn command_at(menu: &Menu, handle: HMENU, position: i32) -> Option<Command> {
        menu.command(unsafe { GetMenuItemID(handle, position) } as i32)
    }

    fn checked_positions(handle: HMENU) -> Vec<u32> {
        let count = unsafe { GetMenuItemCount(handle) } as u32;
        (0..count)
            .filter(|&i| unsafe { GetMenuState(handle, i, MF_BYPOSITION) } & MF_CHECKED != 0)
            .collect()
    }

    #[test]
    fn submenu_items_run_the_right_commands() {
        let saved = saved(Action::Use(HU));
        let keyboard = saved.keyboard.clone();
        let menu = menu(vec![saved]);
        let submenu = unsafe { GetSubMenu(menu.handle, 0) };
        let set = |action| Some(Command::Set(keyboard.clone(), action));
        assert_eq!(command_at(&menu, submenu, 0), set(Action::Use(EN)));
        assert_eq!(command_at(&menu, submenu, 1), set(Action::Use(HU)));
        assert_eq!(command_at(&menu, submenu, 3), set(Action::Ignore));
        let forget = Some(Command::Forget(keyboard.clone()));
        assert_eq!(command_at(&menu, submenu, 4), forget);
    }

    #[test]
    fn only_the_current_choice_is_marked() {
        for (action, position) in [
            (Action::Use(EN), 0),
            (Action::Use(HU), 1),
            (Action::Ignore, 3),
        ] {
            let menu = menu(vec![saved(action)]);
            let submenu = unsafe { GetSubMenu(menu.handle, 0) };
            assert_eq!(checked_positions(submenu), [position]);
        }
    }

    #[test]
    fn menu_without_keyboards() {
        let menu = menu(Vec::new());
        let forget_all = unsafe { GetMenuState(menu.handle, 0, MF_BYPOSITION) };
        assert_ne!(forget_all & MF_GRAYED, 0);
        assert_eq!(command_at(&menu, menu.handle, 3), Some(Command::Exit));
    }

    #[test]
    fn closing_the_menu_is_no_command() {
        assert_eq!(menu(Vec::new()).command(0), None);
    }
}
