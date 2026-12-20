//! Keyboard layout handles.

/// Keyboard layout handle. Only the low 32 bits carry information.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout(pub u32);

impl Layout {
    pub fn parse(hex: &str) -> Option<Self> {
        u32::from_str_radix(hex.trim(), 16).ok().map(Self)
    }

    /// Windows expects the handle sign-extended to pointer size.
    pub fn to_handle(self) -> isize {
        self.0 as i32 as isize
    }

    pub fn from_handle(handle: isize) -> Self {
        Self(handle as u32)
    }

    /// Language ID of the input language.
    pub fn language(self) -> u32 {
        self.0 & 0xFFFF
    }

    /// Registry key name (KLID) of the layout.
    /// `by_layout_id` finds the key whose "Layout Id" value matches.
    pub fn klid(self, by_layout_id: impl Fn(u32) -> Option<String>) -> Option<String> {
        let device = self.0 >> 16;
        match device >> 12 {
            // Variant layout: the handle holds its "Layout Id".
            0xF => by_layout_id(device & 0x0FFF),
            // IME: the handle is the key name.
            0xE => Some(format!("{:08x}", self.0)),
            _ => Some(format!("{device:08x}")),
        }
    }
}

/// Sample layouts for tests.
#[cfg(test)]
pub mod samples {
    use super::Layout;

    pub const EN: Layout = Layout(0x0409_0409);
    pub const HU: Layout = Layout(0xF018_040E);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(id: u32) -> Option<String> {
        (id == 0x18).then(|| "0001040e".to_string())
    }

    #[test]
    fn handle_is_sign_extended() {
        assert_eq!(
            Layout(0xF018_040E).to_handle(),
            0xF018_040E_u32 as i32 as isize
        );
        assert!(Layout(0xF018_040E).to_handle() < 0);
        for layout in [Layout(0xF018_040E), Layout(0x0409_0409)] {
            assert_eq!(Layout::from_handle(layout.to_handle()), layout);
        }
    }

    #[test]
    fn same_language_layouts_stay_distinct() {
        assert_ne!(Layout(0xF018_040E), Layout(0x040E_040E));
        assert_eq!(Layout(0xF018_040E).language(), 0x040E);
    }

    #[test]
    fn klid_by_kind() {
        let klid = |hkl| Layout(hkl).klid(lookup);
        assert_eq!(klid(0x0409_0409).as_deref(), Some("00000409"));
        // English input language with the Hungarian layout.
        assert_eq!(klid(0x040E_0409).as_deref(), Some("0000040e"));
        assert_eq!(klid(0xF018_040E).as_deref(), Some("0001040e"));
        assert_eq!(klid(0xF999_040E), None);
        assert_eq!(klid(0xE001_0411).as_deref(), Some("e0010411"));
    }

    #[test]
    fn parses_hex() {
        assert_eq!(Layout::parse("F018040E"), Some(Layout(0xF018_040E)));
        assert_eq!(Layout::parse("xyz"), None);
        assert_eq!(Layout::parse(""), None);
    }
}
