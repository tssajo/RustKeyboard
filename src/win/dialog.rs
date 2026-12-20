//! Layout selection dialog and message boxes.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON, TDCBF_OK_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_NO_DEFAULT_RADIO_BUTTON, TDF_SIZE_TO_CONTENT,
    TDM_ENABLE_BUTTON, TDN_CREATED, TDN_RADIO_BUTTON_CLICKED, TaskDialogIndirect,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, IDOK, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONQUESTION, MB_OK,
    MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageW, SetForegroundWindow, SetWindowPos,
};
use windows_sys::core::HRESULT;

use super::{APP_NAME, IGNORE_DEVICE, instance, layouts, wide, without_access_key};
use crate::identity::Keyboard;
use crate::settings::Action;

const ID_IGNORE: i32 = 100;
const ID_FIRST_LAYOUT: i32 = 1000;

/// Asks for the layout of a keyboard. None if canceled.
pub fn ask_layout(keyboard: &Keyboard) -> Option<Action> {
    let layouts = layouts::installed_with_names();
    let names: Vec<_> = layouts
        .iter()
        .map(|(_, name)| wide(&without_access_key(name)))
        .collect();
    let radio_buttons: Vec<_> = (ID_FIRST_LAYOUT..)
        .zip(&names)
        .map(|(id, name)| button(id, name))
        .collect();
    let ignore_text = wide(IGNORE_DEVICE);
    let buttons = [button(ID_IGNORE, &ignore_text)];
    let title = wide(APP_NAME);
    let heading = wide("Which layout does this keyboard use?");
    let model = keyboard.model.replace('&', "  ");
    let content = wide(&format!("{}\n{model}", keyboard.name));

    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: instance(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_NO_DEFAULT_RADIO_BUTTON | TDF_SIZE_TO_CONTENT,
        dwCommonButtons: TDCBF_OK_BUTTON | TDCBF_CANCEL_BUTTON,
        pszWindowTitle: title.as_ptr(),
        pszMainInstruction: heading.as_ptr(),
        pszContent: content.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDOK,
        cRadioButtons: radio_buttons.len() as u32,
        pRadioButtons: radio_buttons.as_ptr(),
        pfCallback: Some(on_notification),
        ..Default::default()
    };
    let (mut pressed, mut selected) = (0, 0);
    let result = unsafe { TaskDialogIndirect(&config, &mut pressed, &mut selected, null_mut()) };
    if result != S_OK {
        show_error(&format!("Could not open the dialog (0x{result:08X})."));
        return None;
    }
    match pressed {
        ID_IGNORE => Some(Action::Ignore),
        IDOK => {
            let index = usize::try_from(selected - ID_FIRST_LAYOUT).ok()?;
            layouts.get(index).map(|&(layout, _)| Action::Use(layout))
        }
        _ => None,
    }
}

fn button(id: i32, text: &[u16]) -> TASKDIALOG_BUTTON {
    TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: text.as_ptr(),
    }
}

/// OK stays disabled until a layout is selected, so a stray Enter does nothing.
unsafe extern "system" fn on_notification(
    dialog: HWND,
    message: u32,
    _: WPARAM,
    _: LPARAM,
    _: isize,
) -> HRESULT {
    let enable_ok = |enabled: bool| unsafe {
        let (id, enabled) = (IDOK as WPARAM, LPARAM::from(enabled));
        SendMessageW(dialog, TDM_ENABLE_BUTTON as u32, id, enabled);
    };
    match message as i32 {
        TDN_CREATED => {
            enable_ok(false);
            unsafe {
                // Topmost, because Windows may refuse the foreground change.
                SetWindowPos(dialog, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                SetForegroundWindow(dialog);
            }
        }
        TDN_RADIO_BUTTON_CLICKED => enable_ok(true),
        _ => {}
    }
    S_OK
}

pub fn show_error(text: &str) {
    message_box(text, MB_OK | MB_ICONERROR);
}

pub fn confirm(text: &str) -> bool {
    message_box(text, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES
}

fn message_box(text: &str, style: MESSAGEBOX_STYLE) -> i32 {
    let (text, title) = (wide(text), wide(APP_NAME));
    let style = style | MB_SETFOREGROUND;
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), style) }
}
