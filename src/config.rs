//! Settings file: `key = value` lines, `#` for comments.

use std::path::PathBuf;

pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+V";

const TEMPLATE: &str = "\
# md-paste settings. Restart md-paste after changing this file.

# Shortcut that converts the clipboard and pastes it.
# Examples: Ctrl+Alt+V, Ctrl+Shift+Alt+V, Ctrl+Shift+F9
hotkey = Ctrl+Alt+V

# false = only convert; press Ctrl+V yourself afterwards.
auto_paste = true

# Show a notification after each paste. Also in the tray menu.
notifications = true
";

#[derive(Debug, PartialEq)]
pub struct Config {
    pub hotkey: String,
    pub auto_paste: bool,
    pub notifications: bool,
}

pub fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("md-paste").join("settings.txt"))
}

pub fn parse(text: &str) -> Config {
    let mut config = Config {
        hotkey: DEFAULT_HOTKEY.to_string(),
        auto_paste: true,
        notifications: true,
    };
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            match key.trim() {
                "hotkey" if !value.is_empty() => config.hotkey = value.to_string(),
                "auto_paste" => config.auto_paste = !value.eq_ignore_ascii_case("false"),
                "notifications" => config.notifications = !value.eq_ignore_ascii_case("false"),
                _ => {}
            }
        }
    }
    config
}

/// Reads the settings, writing the commented default file on first run.
pub fn load() -> Config {
    let Some(path) = path() else {
        return parse("");
    };
    if !path.exists() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, TEMPLATE);
    }
    parse(&std::fs::read_to_string(&path).unwrap_or_default())
}

/// Sets one key, keeping every other line as the user wrote it.
fn with_value(text: &str, key: &str, value: &str) -> String {
    let new_line = format!("{key} = {value}");
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| match line.split_once('=') {
            Some((k, _)) if k.trim() == key => {
                found = true;
                new_line.clone()
            }
            _ => line.to_string(),
        })
        .collect();
    if !found {
        lines.push(new_line);
    }
    lines.join("\n") + "\n"
}

pub fn save_notifications(on: bool) -> std::io::Result<()> {
    let path = path().ok_or(std::io::ErrorKind::NotFound)?;
    let text = std::fs::read_to_string(&path)?;
    std::fs::write(&path, with_value(&text, "notifications", &on.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_matches_defaults() {
        assert_eq!(parse(TEMPLATE), parse(""));
    }

    #[test]
    fn reads_values_and_ignores_noise() {
        let c =
            parse("\u{feff}# hotkey = X\r\nhotkey = Ctrl+Shift+F9\r\nauto_paste = False\r\njunk");
        assert_eq!(c.hotkey, "Ctrl+Shift+F9");
        assert!(!c.auto_paste);
    }

    #[test]
    fn saving_keeps_other_lines() {
        let old = "# note\nhotkey = Ctrl+Shift+F9\n";
        let off = with_value(old, "notifications", "false");
        assert_eq!(off, format!("{old}notifications = false\n"));
        assert!(!parse(&off).notifications);
        assert_eq!(
            with_value(&off, "notifications", "true"),
            format!("{old}notifications = true\n")
        );
        assert!(parse(old).notifications);
    }

    #[test]
    fn default_hotkey_is_valid() {
        assert!(DEFAULT_HOTKEY
            .parse::<global_hotkey::hotkey::HotKey>()
            .is_ok());
    }
}
