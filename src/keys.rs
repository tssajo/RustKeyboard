//! Decides which raw key events count as typing.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_PACKET, VK_PROCESSKEY};
use windows_sys::Win32::UI::WindowsAndMessaging::RI_KEY_BREAK;

/// True for a real key press. Shift, Ctrl and the like count: the user taps Shift to force a switch.
pub fn is_key_press(flags: u16, vkey: u16) -> bool {
    let released = u32::from(flags) & RI_KEY_BREAK != 0;
    !released && !matches!(vkey, 0x00 | 0xFF | VK_PACKET | VK_PROCESSKEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_CONTROL, VK_MENU, VK_SHIFT};
    use windows_sys::Win32::UI::WindowsAndMessaging::RI_KEY_E0;

    #[test]
    fn modifiers_count_as_key_presses() {
        for vkey in [VK_SHIFT, VK_CONTROL, VK_MENU] {
            assert!(is_key_press(0, vkey));
            assert!(is_key_press(RI_KEY_E0 as u16, vkey));
        }
    }

    #[test]
    fn letters_count_but_releases_do_not() {
        assert!(is_key_press(0, VK_A));
        assert!(!is_key_press(RI_KEY_BREAK as u16, VK_A));
        assert!(!is_key_press((RI_KEY_BREAK | RI_KEY_E0) as u16, VK_SHIFT));
    }

    #[test]
    fn fake_keys_are_ignored() {
        for vkey in [0x00, 0xFF, VK_PACKET, VK_PROCESSKEY] {
            assert!(!is_key_press(0, vkey));
        }
    }
}
