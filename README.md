# RustKeyboard

Switch the Windows keyboard layout automatically, based on the physical keyboard you type on.

If you use two or more keyboards with different languages (for example, a Hungarian one and an English one), you should not have to switch the layout by hand. Type on a keyboard, and Windows changes to its layout.

The switch is **global**: all programs and the Windows default change together. There are no per-window layouts.

## Features

- Remembers a layout for each physical keyboard. Asks once, the first time you press a key on a new one.
- Recognizes a keyboard when you reconnect it, and is designed to do so in another USB port too.
- Can ignore devices that only act like keyboards, such as some mice and presenters.
- Filters out phantom key presses: keyboard events that Windows reports although nobody pressed a key, such as input without a device or with an invalid key code. In daily use, the original RightKeyboard sometimes asked for a layout out of nowhere. That has not happened with RustKeyboard.
- Can start with Windows.
- One small native program: no .NET or other runtime, no driver, no keyboard hooks. It runs without administrator rights.
- Uses very little memory: about 2 MB, compared with about 25 MB for the original RightKeyboard (private memory, measured on the same PC).

## Requirements

- 64-bit Windows 10 or 11. Developed and tested on Windows 10. It should also work on Windows 11, but that has not been tested yet.
- The keyboard layouts you need, already added in the Windows language settings. RustKeyboard only switches between them.

## Installation

1. Download `RustKeyboard-<version>-setup.exe` from the [Releases](https://github.com/tssajo/RustKeyboard/releases) page and run it.
2. Windows asks for administrator approval, because the program is installed in `C:\Program Files\RustKeyboard`.
3. Click **Finish** to start the program. Its icon appears in the notification area, next to the clock.

**You do not need an administrator account to use it.** If your Windows account is not an administrator, enter the password of an administrator account when Windows asks. Only the installation uses that account. RustKeyboard runs under your own account, with your own settings.

**No administrator password?** Download the standalone version, `RustKeyboard.exe`, and put it in any folder of your own. It needs no installation. It saves its settings in the same place as the installed version.

**Windows may show a warning**, because the program is not signed with a paid certificate. In the "Windows protected your PC" window, click **More info**, then **Run anyway**. Some antivirus programs may also report it by mistake. If you prefer, build it yourself (see [Building](#building)).

**To update**, run the new setup file. It closes the running program and keeps your settings.

**To uninstall**, use the list of installed apps in Windows. This also turns off "Start with Windows". The uninstaller may keep your settings file. You can delete it yourself, see [Where the settings are saved](#where-the-settings-are-saved).

## Usage

Press a key on each keyboard. A window asks which layout that keyboard uses. From then on, the layout changes when you type on it.

**Tip: tap Shift first when you change keyboards.** Windows reports a key only after it was typed, so the first key may still use the previous layout. Shift switches the layout without typing anything.

Click the icon in the notification area (left or right button) to open the menu:

- **Each saved keyboard** has a submenu. Choose another layout, ignore the device, or forget the keyboard.
- **Forget all keyboards...** deletes all saved choices. The program asks again at the next key press.
- **Start with Windows** turns automatic start on or off. It is off at first.
- **Exit** closes the program.

If you cancel the window for a new keyboard, the program asks again after you reconnect that keyboard or restart the program.

## Where the settings are saved

### Keyboards and layouts

The settings are saved in a text file, separately for each Windows user:

```
%LOCALAPPDATA%\RustKeyboard\config.txt
```

This is usually `C:\Users\<your name>\AppData\Local\RustKeyboard\config.txt`. Each keyboard has one line:

```
container:0a1b2c3d-1111-2222-3333-444455556666 | VID_05AC&PID_0250 | Apple Keyboard | F006040E (Hungarian 101-key)
container:4e5f6a7b-7777-8888-9999-aaaabbbbcccc | VID_0A81&PID_0205 | USB Keyboard   | 04090409 (US)
```

The columns are the ID of the keyboard, its manufacturer and product number, its name, and its layout. An ignored device has `ignore` instead of a layout. The layout name in parentheses is only for people who read the file.

Changes are saved immediately. To back up your settings, copy the file. To restore them, exit RustKeyboard, put the file back, and start the program again.

### Start with Windows

This setting is in the registry, also separately for each user:

- Key: `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`
- Value: `RustKeyboard`
- Data: the path of the program, such as `"C:\Program Files\RustKeyboard\RustKeyboard.exe"`

When the option is on, the value exists. When you turn it off, the program deletes the value. If you move the program to another folder, turn the option off and on again.

## Known limitations

- The first key after you change keyboards may still use the previous layout. See the tip above.
- Windows that run as administrator may not follow the switch, because Windows limits what normal programs can send to them.
- Two keyboards of the same model may not be told apart after you move them to other USB ports. The program then asks again.

### Testing

Tested in daily use on Windows 10, including updating the running program, restarting Windows, signing out, and locking the screen.

These should work, but have not been tested:

- Windows 11.
- Sleep and wake.
- Moving a keyboard to another USB port.
- Bluetooth keyboards.
- Two keyboards of the same model.

### Reporting problems

If you find a bug, please open an [issue](https://github.com/tssajo/RustKeyboard/issues). Include your Windows version and your keyboard models. Reports that something on the list above works are welcome too.

## How it works

RustKeyboard uses the Windows Raw Input API, which reports which device each key press came from. When the layout has to change, it asks all programs to switch and changes the Windows default input language.

## Building

Install [Rust](https://rustup.rs) (MSVC toolchain) and the Windows SDK, then run:

```
cargo build --release
```

The program is written to `target\release\RustKeyboard.exe`. It also works without the installer.

To build the installer, install [NSIS](https://nsis.sourceforge.io) and run this after the command above. The setup file is written to `target\`.

```
makensis installer\RustKeyboard.nsi
```

Run the tests with `cargo test`.

## Credits

RustKeyboard is a Rust rewrite of RightKeyboard, a C# program. The original is described in Antoine Aubry's CodeProject article "Using multiple keyboards with different layouts on the same machine" (2007). It was continued by [gmcouto](https://github.com/gmcouto/RightKeyboard) and [mnivet](https://github.com/mnivet/RightKeyboard). Some feature ideas come from [n-a-monterocarvajal](https://github.com/n-a-monterocarvajal/RightKeyboard) and [luismascotto](https://github.com/luismascotto/RightKeyboard).

## License

[MIT](LICENSE). Copyright (c) 2026 Zoltan Frombach.
