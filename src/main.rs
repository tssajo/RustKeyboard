// No console window.
#![windows_subsystem = "windows"]

mod app;
mod identity;
mod keys;
mod layout;
mod settings;
mod store;
mod switcher;
mod win;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GIDC_ARRIVAL, GIDC_REMOVAL,
    GetMessageW, KillTimer, MSG, PBT_APMRESUMEAUTOMATIC, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetTimer, TranslateMessage, WM_DESTROY, WM_INPUT,
    WM_INPUT_DEVICE_CHANGE, WM_LBUTTONUP, WM_POWERBROADCAST, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use app::{App, Reaction};
use layout::Layout;
use settings::Action;
use switcher::Switcher;
use win::menu::{self, Command, Content};
use win::tray::{self, WM_TRAY};
use win::{APP_NAME, dialog, instance, layouts, raw_input, startup, wide};

const ASK_TIMER: usize = 1;
/// Keeps the key that triggered the dialog out of it.
const ASK_DELAY_MS: u32 = 100;

/// Sent when Explorer (re)starts.
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

thread_local! {
    static APP: RefCell<App> = RefCell::default();
}

/// Borrows the state. `f` must not pump messages.
fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(f)
}

fn main() {
    if !is_only_instance() {
        return;
    }
    if let Err(error) = with_app(App::load) {
        dialog::show_error(&format!("Could not load the settings: {error}"));
    }
    save();

    let Some(window) = create_window() else {
        dialog::show_error("Could not create the window.");
        return;
    };
    tray::add_icon(window);
    if !raw_input::register(window) {
        dialog::show_error("Could not register for keyboard input.");
        unsafe { DestroyWindow(window) };
    }
    run_message_loop();
}

/// The mutex lives until the process ends.
fn is_only_instance() -> bool {
    let name = wide(r"Local\RustKeyboard");
    unsafe {
        let mutex = CreateMutexW(null(), 0, name.as_ptr());
        !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Hidden top-level window. Message-only windows miss broadcasts such as TaskbarCreated.
fn create_window() -> Option<HWND> {
    let name = wide(APP_NAME);
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance(),
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    let window = unsafe {
        TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            name.as_ptr(),
            name.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance(),
            null(),
        )
    };
    (!window.is_null()).then_some(window)
}

fn run_message_loop() {
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_INPUT => on_input(window, lparam),
        WM_INPUT_DEVICE_CHANGE => match wparam as u32 {
            GIDC_ARRIVAL => with_app(|app| app.connect(lparam)),
            GIDC_REMOVAL => with_app(|app| app.disconnect(lparam)),
            _ => {}
        },
        WM_TIMER if wparam == ASK_TIMER => {
            unsafe { KillTimer(window, ASK_TIMER) };
            ask();
        }
        WM_TRAY if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) => on_tray_click(window),
        // Layouts may have changed during sleep.
        WM_POWERBROADCAST if wparam as u32 == PBT_APMRESUMEAUTOMATIC => {
            with_app(|app| app.switcher = Switcher::default());
        }
        WM_DESTROY => {
            tray::remove_icon(window);
            unsafe { PostQuitMessage(0) };
        }
        _ if Some(&message) == TASKBAR_CREATED.get() => tray::add_icon(window),
        _ => {}
    }
    // Always: WM_INPUT needs it for cleanup.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn on_input(window: HWND, lparam: LPARAM) {
    let Some(key) = raw_input::read_key(lparam) else {
        return;
    };
    if !keys::is_key_press(key.flags, key.vkey) {
        return;
    }
    let installed = layouts::installed();
    match with_app(|app| app.on_key(key.device, &installed)) {
        Reaction::Nothing => {}
        Reaction::Use(layout) => use_layout(layout),
        Reaction::Ask => {
            unsafe { SetTimer(window, ASK_TIMER, ASK_DELAY_MS, None) };
        }
    }
    save();
}

fn use_layout(layout: Layout) {
    let (window, current) = layouts::foreground();
    if with_app(|app| app.switcher.should_switch(layout, window, current)) {
        layouts::switch_all(layout);
    }
}

fn ask() {
    let Some(keyboard) = with_app(|app| app.asking()) else {
        return;
    };
    let action = dialog::ask_layout(&keyboard);
    with_app(|app| app.answer(action));
    save();
    if let Some(Action::Use(layout)) = action {
        use_layout(layout);
    }
}

fn on_tray_click(window: HWND) {
    // Not while another dialog or menu is open.
    if with_app(|app| std::mem::replace(&mut app.busy, true)) {
        return;
    }
    let content = Content {
        keyboards: with_app(|app| app.saved_keyboards()),
        layouts: layouts::installed()
            .into_iter()
            .map(|layout| (layout, layouts::name(layout)))
            .collect(),
        starts_with_windows: startup::is_enabled(),
    };
    match menu::show(window, &content) {
        Some(Command::Set(keyboard, action)) => with_app(|app| app.set(keyboard, action)),
        Some(Command::Forget(keyboard)) => with_app(|app| app.forget(&keyboard)),
        Some(Command::ForgetAll) => {
            if dialog::confirm("Forget the layouts of all keyboards?") {
                with_app(App::forget_all);
            }
        }
        Some(Command::ToggleStartup) => {
            if let Err(error) = startup::set_enabled(!content.starts_with_windows) {
                dialog::show_error(&format!("Could not change the startup setting: {error}"));
            }
        }
        Some(Command::Exit) => {
            unsafe { DestroyWindow(window) };
        }
        None => {}
    }
    save();
    with_app(|app| app.busy = false);
}

/// Saves the settings if they changed.
fn save() {
    if let Some(text) = with_app(App::take_unsaved)
        && let Err(error) = store::save(&text)
    {
        dialog::show_error(&format!("Could not save the settings: {error}"));
    }
}
