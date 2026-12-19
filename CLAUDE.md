# RustKeyboard

Windows tray program that switches the keyboard layout according to the physical keyboard being typed on. Rust rewrite of RightKeyboard (C#). See `README.md` for features, usage and where settings are saved.

## Status

- Version 1.0.0 is complete. All planned features are built.
- Tested by the user: installing over the running program, uninstalling, restart, sign-out, lock screen. Not tested: see the list in `README.md`.
- The GitHub repository `tssajo/RustKeyboard` is **private**. Never change the visibility or publish a release without asking.
- The user has the program in daily use. **Ask before stopping or replacing it.**
- Do not ask the user to test sleep/resume: they do not use it.
- The user will not pay for code signing.

## Workflow

- Commit and push after each finished logical unit of work, not after each file edit.
- Before every commit: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Unit-test the pure logic.
- Crates: always the latest stable version, looked up, never from memory. Ask before adding one.
- Comments: short and to the point, one line where possible. No paragraphs.
- Keep `README.md` in step with changes users can see.
- `cargo test -- --ignored --nocapture` prints the keyboards and layouts of this PC. Read-only.
- `cargo test resource -- --ignored --nocapture` checks for leaked Windows handles and objects.

## Rules that must not change

- **The switch is global.** It broadcasts to all applications **and** changes the system default input language. The user wants one layout everywhere. This is intentional, not a bug: never change it to "active window only".
- **Never filter out modifiers.** The user taps Shift on a keyboard to force the switch without typing a letter. Shift also opens the dialog for an unknown keyboard.
- **No keyboard hooks.** The first key after changing keyboards may use the old layout. Fixing that needs a low-level hook that swallows and re-sends keys: too fragile.
- Out of scope: GUI frameworks, settings window, About dialog, import/export (copying `config.txt` is enough), device grouping, diagnostics.

## Input and switching

- Ignore input without a device (`hDevice == 0`), key releases, and virtual keys `0x00`, `0xFF`, `VK_PACKET`, `VK_PROCESSKEY`.
- Broadcast when the wanted layout changes, or when the foreground window has another layout. Try only once per window and layout, because some windows never follow.
- Ask Windows for the current layout each time. Do not cache it: a cache broke after sleep in the C# version.
- Compare the whole `HKL`, not the language ID: one language can have several layouts.
- The `HKL` is stored as 32 bits. Sign-extend it on 64-bit.
- `SPI_SETDEFAULTINPUTLANG` can report false failures. Errors are ignored.
- The dialog opens 100 ms after the key press, so the key does not land in it. Only one dialog at a time.

## Keyboard identity

- Raw device name -> instance ID -> device node -> `ContainerId`.
- Internal devices share the container `{00000000-0000-0000-FFFF-FFFFFFFFFFFF}`. Use the instance ID for it and for an empty GUID.
- Keyboards without a serial number may get a new `ContainerId` in another USB port. Fallback: same VID/PID, only if exactly one saved keyboard matches and it is not connected.
- The name comes from the topmost parent with the same container and VID/PID, so a hub built into the keyboard is skipped.

## Design

- Plain Win32 through `windows-sys`. `unsafe` stays in thin wrappers in `src/win/`, apart from the pure logic. The window and message loop are in `src/main.rs`.
- Hidden **top-level** window: message-only windows miss broadcasts such as `TaskbarCreated`.
- `WM_INPUT` must always reach `DefWindowProcW`.
- State lives in a thread-local `RefCell`. Never hold the borrow while something pumps messages (dialogs, menus, `SystemParametersInfoW`).
- The dialog is `TaskDialogIndirect`. It needs the comctl32 v6 manifest, also in unit tests.
- `embed-resource` (build-time only) embeds the icon, manifest and version info from `assets/`.
- `assets/icon.ico` is made from `assets/icon.svg`: 16 to 256 px, all PNG, compressed with `cimages -n --ectlevel 9`.
- A load or save error shows a message. It must never crash or overwrite the settings.

## Installer

- `installer/RustKeyboard.nsi`, built with NSIS (`C:\Program Files (x86)\NSIS\makensis.exe`). Run `cargo build --release` first: the version comes from the exe, which gets it from `Cargo.toml`.
- It runs as the current user and elevates only the machine-wide part, by calling itself with `/ELEVATED`.
- **The current user may not be an administrator.** UAC then uses another account, so elevated code sees the wrong `HKCU` and `%LOCALAPPDATA%`, and must not start the program.
- Windows can start the whole uninstaller as that other account. The elevated part therefore deletes the Run value of all signed-in users through `HKU`.
- It closes the running program with `WM_CLOSE` to the window class `RustKeyboard`.
- Idea for later, only if the user asks: an option to install without administrator rights into the folder of the user. Program Files stays the default.

## License

MIT. Copyright holder and publisher: Zoltan Frombach. The code was written from scratch. The original 2007 C# code is under CPOL 1.02, so do not copy from it or its forks.
