# md-paste

A tray app that pastes the Markdown on your clipboard as rich text into Teams,
Outlook, Gmail, Word, Google Docs and similar editors. Conversion is local;
nothing leaves your machine.

## Use

1. Download `md-paste-<version>-windows-x64-setup.exe` from [Releases](https://github.com/tcneuen/md-paste/releases)
   and run it. It needs no admin rights. It is unsigned, so Windows SmartScreen
   may warn you: choose **More info**, then **Run anyway**.
   An icon appears in the system tray.
2. Copy some Markdown.
3. Click where you want it and press **Ctrl+Alt+V**.

If the clipboard already holds rich text, it is pasted unchanged. After
converting, the original Markdown stays available as the plain-text version.

To check the formatting first, right-click the tray icon and choose **Preview**.
Paste or edit Markdown on the left and see what will be pasted on the right. The
app you paste into may still apply its own fonts and spacing.

Right-click the tray icon to convert without pasting, start at login, turn
notifications on or off, open the settings, or quit.

### Portable version

Prefer not to install? Download
`md-paste-<version>-windows-x64-portable.exe` from the same page and run it from
any folder. Settings are still stored in `%APPDATA%\md-paste`. If you turn on
**Start at login**, keep the file where it is. Only one copy runs at a time, so
quit the old one before starting a newer version.

### Upgrade or remove

To upgrade, run the newer installer; your settings are kept. To remove md-paste,
use **Settings > Apps > Installed apps** in Windows.

## Settings

`%APPDATA%\md-paste\settings.txt`, also reachable from the tray menu. Restart
md-paste after editing.

| Setting | Default | Meaning |
|---|---|---|
| `hotkey` | `Ctrl+Alt+V` | Global shortcut. This overrides Paste Special in Word and Excel. |
| `auto_paste` | `true` | `false` converts only; press Ctrl+V yourself. |
| `notifications` | `true` | Show a notification after each paste. |

## Known limits

- Windows does not let a normal app send keystrokes to one running as
  administrator. Press Ctrl+V yourself there.
- Images are included only when they have a web address. The preview, like the app
  you paste into, downloads them from there.
- The preview needs the WebView2 Runtime, which Windows 11 and up-to-date Windows
  10 already include.
- Blank lines become real empty lines, because Teams and Outlook ignore
  paragraph spacing.
- Text that follows a nested list inside a list item is pasted as an indented
  paragraph between two lists, because Teams discards it otherwise.
- Single line breaks are kept, so hard-wrapped Markdown keeps its wrapping.
- macOS and Linux: the code is structured for them, but the app only converts
  there; automatic paste is not implemented.

## Build

On Windows, with [Rust](https://rustup.rs) installed:

    cargo test
    cargo build --release

From Linux, with `cargo-zigbuild` and the `x86_64-pc-windows-gnu` Rust target:

    cargo zigbuild --release --target x86_64-pc-windows-gnu

## Release

Set `version` in `Cargo.toml`, commit, then push a matching tag such as `v0.1.0`.
GitHub Actions tests the app and its installer, then publishes the installer and
the portable exe as a pre-release. The installer script is `installer/md-paste.iss` (Inno Setup 6).

## License

[MIT](LICENSE)
