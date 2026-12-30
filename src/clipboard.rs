use crate::render;
use arboard::Clipboard;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Converted,
    AlreadyRich,
}

/// Replaces Markdown on the clipboard with rich text. The original Markdown
/// stays as the plain-text version, for editors that only take plain text.
pub fn convert(clipboard: &mut Clipboard) -> Result<Outcome, String> {
    if let Ok(html) = clipboard.get().html() {
        if render::is_already_rich(&html) {
            return Ok(Outcome::AlreadyRich);
        }
    }
    let text = clipboard
        .get_text()
        .map_err(|_| "There is no text on the clipboard".to_string())?;
    if text.trim().is_empty() {
        return Err("There is no text on the clipboard".to_string());
    }
    clipboard
        .set_html(render::to_html(&text), Some(text))
        .map_err(|e| format!("Could not update the clipboard: {e}"))?;
    Ok(Outcome::Converted)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Uses the real clipboard, so all cases share one test.
    #[test]
    fn round_trip() {
        let mut c = Clipboard::new().unwrap();
        c.set_text("# Hé 👋\n\n- **a**").unwrap();
        assert_eq!(convert(&mut c), Ok(Outcome::Converted));
        let html = c.get().html().unwrap();
        assert!(
            html.contains("Hé 👋</h1>") && html.contains("<li><strong>a</strong></li>"),
            "{html}"
        );
        assert_eq!(
            c.get_text().unwrap().replace("\r\n", "\n"),
            "# Hé 👋\n\n- **a**"
        );
        assert_eq!(convert(&mut c), Ok(Outcome::AlreadyRich));

        c.set_html("<div><span>**x**</span></div>", Some("**x**"))
            .unwrap();
        assert_eq!(convert(&mut c), Ok(Outcome::Converted));
        assert!(c.get().html().unwrap().contains("<strong>x</strong>"));

        c.clear().unwrap();
        assert!(convert(&mut c).is_err());
    }
}
