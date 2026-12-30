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
";

#[derive(Debug, PartialEq)]
pub struct Config {
    pub hotkey: String,
    pub auto_paste: bool,
}

pub fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("md-paste").join("settings.txt"))
}

pub fn parse(text: &str) -> Config {
    let mut config = Config {
        hotkey: DEFAULT_HOTKEY.to_string(),
        auto_paste: true,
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
    fn default_hotkey_is_valid() {
        assert!(DEFAULT_HOTKEY
            .parse::<global_hotkey::hotkey::HotKey>()
            .is_ok());
    }
}
