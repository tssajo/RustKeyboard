//! Saved keyboards. Text format, one line each, columns separated by "|":
//! id, model, keyboard name, layout code (layout name) or "ignore".

use crate::identity::Keyboard;
use crate::layout::Layout;

const IGNORE: &str = "ignore";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Use(Layout),
    Ignore,
}

#[derive(Debug, PartialEq)]
struct Entry {
    keyboard: Keyboard,
    action: Action,
}

#[derive(Debug, Default, PartialEq)]
pub struct Settings {
    entries: Vec<Entry>,
    /// Lines we could not parse. Kept, so a save does not lose them.
    other_lines: Vec<String>,
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            match parse_line(line) {
                Some(entry) => settings.set(entry.keyboard, entry.action),
                None => settings.other_lines.push(line.to_string()),
            }
        }
        settings
    }

    /// The layout names are only for people who read the file.
    pub fn to_text(&self, layout_name: impl Fn(Layout) -> String) -> String {
        let mut text = String::new();
        for line in &self.other_lines {
            text += line;
            text.push('\n');
        }
        let rows: Vec<_> = self
            .entries
            .iter()
            .map(|Entry { keyboard, action }| {
                let action = match action {
                    Action::Use(layout) => format!("{:08X} ({})", layout.0, layout_name(*layout)),
                    Action::Ignore => IGNORE.to_string(),
                };
                let name = keyboard
                    .name
                    .replace(|c: char| c.is_control() || c == '|', " ");
                [keyboard.id.clone(), keyboard.model.clone(), name, action]
            })
            .collect();
        // Pad with spaces, so the columns line up in a text editor.
        let width = |column: usize| rows.iter().map(|r| r[column].chars().count()).max();
        let [id_width, model_width, name_width] = [0, 1, 2].map(|c| width(c).unwrap_or(0));
        for [id, model, name, action] in &rows {
            text +=
                &format!("{id:id_width$} | {model:model_width$} | {name:name_width$} | {action}\n");
        }
        text
    }

    pub fn get(&self, id: &str) -> Option<Action> {
        self.entries
            .iter()
            .find(|e| e.keyboard.id == id)
            .map(|e| e.action)
    }

    /// Adds the keyboard or replaces its entry.
    pub fn set(&mut self, keyboard: Keyboard, action: Action) {
        self.remove(&keyboard.id);
        self.entries.push(Entry { keyboard, action });
    }

    /// Reuses the entry of a keyboard whose ID changed, e.g. in another USB port.
    /// Only if exactly one disconnected entry has the same model. Returns true if adopted.
    pub fn adopt(&mut self, keyboard: &Keyboard, is_connected: impl Fn(&str) -> bool) -> bool {
        if keyboard.model.is_empty() {
            return false;
        }
        let mut candidates = self
            .entries
            .iter_mut()
            .filter(|e| e.keyboard.model == keyboard.model && !is_connected(&e.keyboard.id));
        match (candidates.next(), candidates.next()) {
            (Some(entry), None) => {
                entry.keyboard = keyboard.clone();
                true
            }
            _ => false,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Keyboard, Action)> {
        self.entries.iter().map(|e| (&e.keyboard, e.action))
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|e| e.keyboard.id != id);
    }

    /// Also drops the lines we could not parse.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

fn parse_line(line: &str) -> Option<Entry> {
    let mut fields = line.split('|').map(str::trim);
    let id = fields.next().filter(|id| !id.is_empty())?.to_string();
    let model = fields.next()?.to_string();
    let name = fields.next()?.to_string();
    let action = match fields.next()?.split(' ').next()? {
        IGNORE => Action::Ignore,
        hex => Action::Use(Layout::parse(hex)?),
    };
    let keyboard = Keyboard { id, model, name };
    Some(Entry { keyboard, action })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::samples;

    const EN: Action = Action::Use(samples::EN);
    const HU: Action = Action::Use(samples::HU);

    fn keyboard(id: &str, model: &str) -> Keyboard {
        Keyboard {
            id: id.into(),
            model: model.into(),
            name: "USB Keyboard".into(),
        }
    }

    fn text(settings: &Settings) -> String {
        settings.to_text(|_| "Name".into())
    }

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.set(keyboard("container:a", "VID_1111&PID_2222"), HU);
        s.set(keyboard(r"instance:HID\X", ""), Action::Ignore);
        assert_eq!(Settings::parse(&text(&s)), s);
    }

    #[test]
    fn name_cannot_break_the_format() {
        let mut s = Settings::default();
        let mut k = keyboard("a", "");
        k.name = "My|new\nkeyboard".into();
        s.set(k, EN);
        assert_eq!(text(&s), "a |  | My new keyboard | 04090409 (Name)\n");
    }

    #[test]
    fn columns_line_up() {
        let mut s = Settings::default();
        s.set(keyboard("long id", "M"), EN);
        s.set(keyboard("id", ""), Action::Ignore);
        let expected = "long id | M | USB Keyboard | 04090409 (Name)\n\
                        id      |   | USB Keyboard | ignore\n";
        assert_eq!(text(&s), expected);
        assert_eq!(Settings::parse(expected), s);
    }

    #[test]
    fn unknown_lines_survive_a_save() {
        let s = Settings::parse("# note\na | M | K | not-hex\nb | M | K | 04090409\r\n\n");
        assert_eq!(s.get("b"), Some(EN));
        assert_eq!(s.get("a"), None);
        assert_eq!(
            text(&s),
            "# note\na | M | K | not-hex\nb | M | K | 04090409 (Name)\n"
        );
    }

    #[test]
    fn clear_empties_the_file() {
        let mut s = Settings::parse("broken\na | M | K | 04090409\n");
        s.clear();
        assert_eq!(text(&s), "");
    }

    #[test]
    fn set_replaces() {
        let mut s = Settings::default();
        s.set(keyboard("a", ""), EN);
        s.set(keyboard("a", ""), HU);
        assert_eq!(s.get("a"), Some(HU));
        assert_eq!(text(&s).lines().count(), 1);
    }

    #[test]
    fn moved_keyboard_is_adopted() {
        let mut s = Settings::default();
        s.set(keyboard("old", "M"), HU);
        assert!(s.adopt(&keyboard("new", "M"), |_| false));
        assert_eq!(s.get("new"), Some(HU));
        assert_eq!(s.get("old"), None);
    }

    #[test]
    fn no_adoption_if_connected_ambiguous_or_unknown_model() {
        let mut s = Settings::default();
        s.set(keyboard("a", "M"), HU);
        s.set(keyboard("x", ""), HU);
        assert!(!s.adopt(&keyboard("new", "M"), |id| id == "a"));
        assert!(!s.adopt(&keyboard("new", "Other"), |_| false));
        assert!(!s.adopt(&keyboard("new", ""), |_| false));
        s.set(keyboard("b", "M"), EN);
        assert!(!s.adopt(&keyboard("new", "M"), |_| false));
        // With "a" connected, "b" is the only candidate.
        assert!(s.adopt(&keyboard("new", "M"), |id| id == "a"));
        assert_eq!(s.get("new"), Some(EN));
    }

    #[test]
    fn layout_name_is_only_a_note() {
        let mut s = Settings::default();
        s.set(keyboard("a", "M"), EN);
        assert_eq!(text(&s), "a | M | USB Keyboard | 04090409 (Name)\n");
        assert_eq!(
            Settings::parse("a | M | K | 04090409 (A (b) / c)").get("a"),
            Some(EN)
        );
        assert_eq!(Settings::parse("a | M | K | 04090409").get("a"), Some(EN));
    }
}
