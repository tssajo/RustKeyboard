//! Decides when to broadcast a layout switch.

use crate::layout::Layout;

#[derive(Default)]
pub struct Switcher {
    /// Layout of the last broadcast.
    applied: Option<Layout>,
    /// Window that has not followed the last broadcast yet.
    pending: Option<isize>,
}

impl Switcher {
    /// Call on each key press. `current` is the layout of the foreground `window`.
    pub fn should_switch(&mut self, wanted: Layout, window: isize, current: Layout) -> bool {
        if self.applied == Some(wanted) {
            if current == wanted {
                self.pending = None;
                return false;
            }
            // Some windows never follow. Try only once for each.
            if self.pending == Some(window) {
                return false;
            }
        }
        self.applied = Some(wanted);
        self.pending = Some(window);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: Layout = Layout(0x0409_0409);
    const HU: Layout = Layout(0xF018_040E);

    #[test]
    fn first_key_always_broadcasts() {
        // Other windows may differ even if the foreground one matches.
        let mut s = Switcher::default();
        assert!(s.should_switch(EN, 1, EN));
        assert!(!s.should_switch(EN, 1, EN));
    }

    #[test]
    fn alternating_keyboards_switch_every_time() {
        let mut s = Switcher::default();
        assert!(s.should_switch(EN, 1, HU));
        assert!(s.should_switch(HU, 1, EN));
        assert!(s.should_switch(EN, 1, HU));
    }

    #[test]
    fn stuck_window_is_tried_once() {
        let mut s = Switcher::default();
        assert!(s.should_switch(HU, 1, EN));
        assert!(!s.should_switch(HU, 1, EN));
        assert!(!s.should_switch(HU, 1, EN));
        // Another window gets its own try.
        assert!(s.should_switch(HU, 2, EN));
    }

    #[test]
    fn manual_change_is_corrected() {
        let mut s = Switcher::default();
        assert!(s.should_switch(HU, 1, EN));
        assert!(!s.should_switch(HU, 1, HU));
        assert!(s.should_switch(HU, 1, EN));
    }
}
