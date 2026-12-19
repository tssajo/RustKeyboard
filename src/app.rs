//! Application state. Nothing here may pump messages: the state is borrowed meanwhile.

use std::collections::{HashMap, HashSet};
use std::io;

use crate::identity::Keyboard;
use crate::layout::Layout;
use crate::settings::{Action, Settings};
use crate::store;
use crate::switcher::Switcher;
use crate::win::{devices, layouts, raw_input};

#[derive(Debug, PartialEq)]
pub enum Reaction {
    Nothing,
    Use(Layout),
    /// Open the dialog for `App::asking`.
    Ask,
}

/// A keyboard with a saved choice, for the menu.
#[derive(Debug, PartialEq)]
pub struct SavedKeyboard {
    pub keyboard: Keyboard,
    pub action: Action,
    pub connected: bool,
}

#[derive(Default)]
pub struct App {
    settings: Settings,
    unsaved: bool,
    /// Set if loading failed, so the existing file is not overwritten.
    read_only: bool,
    pub switcher: Switcher,
    /// Connected keyboards by raw input handle.
    keyboards: HashMap<isize, Keyboard>,
    /// Canceled in the dialog. Not asked again until reconnected.
    dismissed: HashSet<String>,
    asking: Option<Keyboard>,
    /// A dialog or menu is open.
    pub busy: bool,
}

impl App {
    pub fn load(&mut self) -> io::Result<()> {
        let loaded = store::load();
        self.read_only = loaded.is_err();
        if let Some(text) = loaded? {
            self.settings = Settings::parse(&text);
            // Updates files from older versions.
            self.unsaved = self.text() != text;
        }
        Ok(())
    }

    fn text(&self) -> String {
        self.settings.to_text(layouts::layout_name)
    }

    /// Text to save, if anything changed since the last call.
    pub fn take_unsaved(&mut self) -> Option<String> {
        let unsaved = std::mem::take(&mut self.unsaved);
        (unsaved && !self.read_only).then(|| self.text())
    }

    pub fn set(&mut self, keyboard: Keyboard, action: Action) {
        self.settings.set(keyboard, action);
        self.unsaved = true;
    }

    fn is_connected(&self, id: &str) -> bool {
        self.keyboards.values().any(|k| k.id == id)
    }

    /// Sorted by name.
    pub fn saved_keyboards(&self) -> Vec<SavedKeyboard> {
        let mut saved: Vec<_> = self
            .settings
            .iter()
            .map(|(keyboard, action)| SavedKeyboard {
                keyboard: keyboard.clone(),
                action,
                connected: self.is_connected(&keyboard.id),
            })
            .collect();
        saved.sort_by(|a, b| {
            let key = |s: &SavedKeyboard| (s.keyboard.name.to_lowercase(), s.keyboard.id.clone());
            key(a).cmp(&key(b))
        });
        saved
    }

    pub fn connect(&mut self, device: isize) {
        if let Some(raw_name) = raw_input::device_name(device) {
            let keyboard = devices::describe(&raw_name);
            self.keyboards.insert(device, keyboard);
        }
    }

    pub fn disconnect(&mut self, device: isize) {
        if let Some(keyboard) = self.keyboards.remove(&device) {
            self.dismissed.remove(&keyboard.id);
        }
    }

    pub fn on_key(&mut self, device: isize, installed: &[Layout]) -> Reaction {
        if !self.keyboards.contains_key(&device) {
            self.connect(device);
        }
        let Some(keyboard) = self.keyboards.get(&device) else {
            return Reaction::Nothing;
        };
        let mut action = self.settings.get(&keyboard.id);
        if action.is_none() {
            let is_connected = |id: &str| self.keyboards.values().any(|k| k.id == id);
            if self.settings.adopt(keyboard, is_connected) {
                self.unsaved = true;
                action = self.settings.get(&keyboard.id);
            }
        }
        match action {
            Some(Action::Ignore) => Reaction::Nothing,
            Some(Action::Use(layout)) if installed.contains(&layout) => Reaction::Use(layout),
            // New keyboard, or its layout was uninstalled.
            _ if self.busy || self.dismissed.contains(&keyboard.id) => Reaction::Nothing,
            _ => {
                self.asking = Some(keyboard.clone());
                self.busy = true;
                Reaction::Ask
            }
        }
    }

    pub fn asking(&self) -> Option<Keyboard> {
        self.asking.clone()
    }

    /// Stores the answer of the dialog. None means canceled.
    pub fn answer(&mut self, action: Option<Action>) {
        self.busy = false;
        match (self.asking.take(), action) {
            (Some(keyboard), Some(action)) => self.set(keyboard, action),
            (Some(keyboard), None) => {
                self.dismissed.insert(keyboard.id);
            }
            (None, _) => {}
        }
    }

    /// Asks again at the next key press.
    pub fn forget(&mut self, keyboard: &Keyboard) {
        self.settings.remove(&keyboard.id);
        self.dismissed.remove(&keyboard.id);
        self.unsaved = true;
    }

    pub fn forget_all(&mut self) {
        self.settings.clear();
        self.dismissed.clear();
        self.unsaved = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: Layout = Layout(0x0409_0409);
    const HU: Layout = Layout(0xF018_040E);
    const INSTALLED: &[Layout] = &[EN, HU];

    fn keyboard(id: &str) -> Keyboard {
        Keyboard {
            id: id.into(),
            model: "M".into(),
            name: id.into(),
        }
    }

    fn app(connected: &[(isize, &str)]) -> App {
        let mut app = App::default();
        for &(device, id) in connected {
            app.keyboards.insert(device, keyboard(id));
        }
        app
    }

    #[test]
    fn new_keyboard_is_asked_once_then_used() {
        let mut app = app(&[(1, "a")]);
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Ask);
        // The dialog is open.
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Nothing);
        app.answer(Some(Action::Use(HU)));
        assert!(app.take_unsaved().is_some());
        assert!(app.take_unsaved().is_none());
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Use(HU));
    }

    #[test]
    fn canceled_keyboard_is_asked_again_after_reconnecting() {
        let mut app = app(&[(1, "a")]);
        app.on_key(1, INSTALLED);
        app.answer(None);
        assert!(app.take_unsaved().is_none());
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Nothing);
        app.disconnect(1);
        app.keyboards.insert(2, keyboard("a"));
        assert_eq!(app.on_key(2, INSTALLED), Reaction::Ask);
    }

    #[test]
    fn ignored_device_does_nothing() {
        let mut app = app(&[(1, "a")]);
        app.set(keyboard("a"), Action::Ignore);
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Nothing);
        assert!(!app.busy);
    }

    #[test]
    fn uninstalled_layout_asks_again() {
        let mut app = app(&[(1, "a")]);
        app.set(keyboard("a"), Action::Use(HU));
        assert_eq!(app.on_key(1, &[EN]), Reaction::Ask);
    }

    #[test]
    fn moved_keyboard_keeps_its_layout() {
        let mut app = app(&[(1, "new port")]);
        app.settings.set(keyboard("old port"), Action::Use(HU));
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Use(HU));
        assert!(app.take_unsaved().is_some());
    }

    #[test]
    fn second_identical_keyboard_is_asked() {
        let mut app = app(&[(1, "first"), (2, "second")]);
        app.settings.set(keyboard("first"), Action::Use(HU));
        assert_eq!(app.on_key(2, INSTALLED), Reaction::Ask);
    }

    #[test]
    fn saved_keyboards_are_sorted_and_show_the_connection() {
        let mut app = app(&[(1, "b")]);
        app.set(keyboard("b"), Action::Use(HU));
        app.set(keyboard("A"), Action::Ignore);
        let saved = app.saved_keyboards();
        let summary: Vec<_> = saved
            .iter()
            .map(|s| (s.keyboard.id.as_str(), s.action, s.connected))
            .collect();
        let expected = [("A", Action::Ignore, false), ("b", Action::Use(HU), true)];
        assert_eq!(summary, expected);
    }

    #[test]
    fn forgotten_keyboard_is_asked_again() {
        let mut app = app(&[(1, "a"), (2, "b")]);
        app.set(keyboard("a"), Action::Ignore);
        app.set(keyboard("b"), Action::Use(HU));
        app.forget(&keyboard("a"));
        assert!(app.take_unsaved().is_some());
        assert_eq!(app.on_key(2, INSTALLED), Reaction::Use(HU));
        assert_eq!(app.on_key(1, INSTALLED), Reaction::Ask);
    }

    #[test]
    fn failed_load_never_saves() {
        let mut app = app(&[]);
        app.read_only = true;
        app.set(keyboard("a"), Action::Use(EN));
        assert!(app.take_unsaved().is_none());
    }
}
