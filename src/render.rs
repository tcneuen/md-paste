//! Markdown to HTML that survives pasting into Office, Teams and Google editors.
//! Those editors drop stylesheets, so all styling is inline.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

const MONO: &str = "font-family:Consolas,'Courier New',monospace";
const CELL: &str = "border:1px solid #bfbfbf;padding:4px 8px";
/// Raw HTML tags that are let through; anything else is shown as text.
const ALLOWED_TAGS: [&str; 8] = ["br", "u", "b", "i", "sub", "sup", "strong", "em"];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn safe_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:", "tel:", "msteams:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

fn is_web(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Allows only bare tags, with no attributes, from `ALLOWED_TAGS`.
fn raw_html(s: &str) -> String {
    let name = s
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_matches('/')
        .trim()
        .to_ascii_lowercase();
    if ALLOWED_TAGS.contains(&name.as_str()) {
        s.to_string()
    } else {
        escape(s)
    }
}

pub fn to_html(markdown: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut out = String::new();
    let mut alignments: Vec<Alignment> = Vec::new();
    let mut column = 0;
    let mut in_head = false;
    // One entry per open link: whether an <a> was written for it.
    let mut links: Vec<bool> = Vec::new();
    // URL and alt text of the image being read.
    let mut image: Option<(String, String)> = None;

    for event in Parser::new_ext(markdown, options) {
        if let Some((_, alt)) = image.as_mut() {
            match &event {
                Event::Text(t) | Event::Code(t) => {
                    alt.push_str(t);
                    continue;
                }
                Event::End(TagEnd::Image) => {}
                _ => continue,
            }
        }
        match event {
            Event::Text(t) => out.push_str(&escape(&t)),
            Event::Code(t) => out.push_str(&format!(
                "<code style=\"{MONO};background-color:#f2f2f2\">{}</code>",
                escape(&t)
            )),
            Event::Html(t) | Event::InlineHtml(t) => out.push_str(&raw_html(&t)),
            // Kept as a visible break: people expect the lines they typed.
            Event::SoftBreak | Event::HardBreak => out.push_str("<br>"),
            Event::Rule => out.push_str("<hr>"),
            Event::TaskListMarker(done) => out.push_str(if done { "☑ " } else { "☐ " }),
            Event::Start(tag) => match tag {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { level, .. } => out.push_str(&format!("<{level}>")),
                Tag::BlockQuote(_) => out.push_str(
                    "<blockquote style=\"border-left:3px solid #c8c8c8;margin-left:0;padding-left:12px;color:#555555\">",
                ),
                Tag::CodeBlock(kind) => {
                    let lang = match &kind {
                        CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or(""),
                        CodeBlockKind::Indented => "",
                    };
                    let class = if lang.is_empty() {
                        String::new()
                    } else {
                        format!(" class=\"language-{}\"", escape(lang))
                    };
                    out.push_str(&format!(
                        "<pre style=\"{MONO};background-color:#f2f2f2;padding:8px\"><code{class} style=\"{MONO}\">"
                    ));
                }
                Tag::List(None) => out.push_str("<ul>"),
                Tag::List(Some(1)) => out.push_str("<ol>"),
                Tag::List(Some(n)) => out.push_str(&format!("<ol start=\"{n}\">")),
                Tag::Item => out.push_str("<li>"),
                Tag::Table(a) => {
                    alignments = a;
                    out.push_str("<table style=\"border-collapse:collapse\">");
                }
                Tag::TableHead => {
                    in_head = true;
                    column = 0;
                    out.push_str("<tr>");
                }
                Tag::TableRow => {
                    column = 0;
                    out.push_str("<tr>");
                }
                Tag::TableCell => {
                    let align = match alignments.get(column) {
                        Some(Alignment::Center) => "center",
                        Some(Alignment::Right) => "right",
                        _ => "left",
                    };
                    let (name, extra) = if in_head {
                        ("th", ";background-color:#f2f2f2")
                    } else {
                        ("td", "")
                    };
                    out.push_str(&format!("<{name} style=\"{CELL};text-align:{align}{extra}\">"));
                }
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<s>"),
                Tag::Link { dest_url, link_type, .. } => {
                    let url = if link_type == pulldown_cmark::LinkType::Email {
                        format!("mailto:{dest_url}")
                    } else {
                        dest_url.to_string()
                    };
                    let ok = safe_link(&url);
                    links.push(ok);
                    if ok {
                        out.push_str(&format!("<a href=\"{}\">", escape(&url)));
                    }
                }
                Tag::Image { dest_url, .. } => image = Some((dest_url.to_string(), String::new())),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => out.push_str("</p>"),
                TagEnd::Heading(level) => out.push_str(&format!("</{level}>")),
                TagEnd::BlockQuote(_) => out.push_str("</blockquote>"),
                TagEnd::CodeBlock => {
                    if out.ends_with('\n') {
                        out.pop();
                    }
                    out.push_str("</code></pre>");
                }
                TagEnd::List(ordered) => out.push_str(if ordered { "</ol>" } else { "</ul>" }),
                TagEnd::Item => out.push_str("</li>"),
                TagEnd::Table => out.push_str("</table>"),
                TagEnd::TableHead => {
                    in_head = false;
                    out.push_str("</tr>");
                }
                TagEnd::TableRow => out.push_str("</tr>"),
                TagEnd::TableCell => {
                    column += 1;
                    out.push_str(if in_head { "</th>" } else { "</td>" });
                }
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</s>"),
                TagEnd::Link => {
                    if links.pop() == Some(true) {
                        out.push_str("</a>");
                    }
                }
                TagEnd::Image => {
                    if let Some((url, alt)) = image.take() {
                        if is_web(&url) {
                            out.push_str(&format!(
                                "<img src=\"{}\" alt=\"{}\">",
                                escape(&url),
                                escape(&alt)
                            ));
                        } else {
                            out.push_str(&escape(&alt));
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    out
}

/// True when clipboard HTML has real structure, so it is already rich text.
/// Code editors also offer HTML, but only coloured `div`/`span`/`pre` markup.
pub fn is_already_rich(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    [
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "ul",
        "ol",
        "li",
        "table",
        "strong",
        "b",
        "em",
        "i",
        "a",
        "blockquote",
    ]
    .iter()
    .any(|tag| lower.contains(&format!("<{tag}>")) || lower.contains(&format!("<{tag} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_formatting() {
        assert_eq!(
            to_html("**b** *i* ~~s~~ [x](https://e.com?a=1&b=2)"),
            "<p><strong>b</strong> <em>i</em> <s>s</s> <a href=\"https://e.com?a=1&amp;b=2\">x</a></p>"
        );
        assert_eq!(to_html("## Hi"), "<h2>Hi</h2>");
    }

    #[test]
    fn nested_lists_stay_inside_their_item() {
        assert_eq!(
            to_html("- a\n  - b\n- c"),
            "<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>"
        );
        assert_eq!(to_html("3. x"), "<ol start=\"3\"><li>x</li></ol>");
        assert_eq!(
            to_html("- [x] d\n- [ ] t"),
            "<ul><li>☑ d</li><li>☐ t</li></ul>"
        );
    }

    #[test]
    fn table_has_borders_headers_and_alignment() {
        let html = to_html("| A | N |\n|---|--:|\n| x | 1 |\n| y | 2 |");
        assert_eq!(html.matches("<th ").count(), 2);
        assert_eq!(html.matches("<td ").count(), 4);
        assert_eq!(html.matches("text-align:right").count(), 3);
        assert!(html.contains("border:1px solid"));
    }

    #[test]
    fn code_block_keeps_newlines_and_escapes() {
        let html = to_html("```rust\nif a < b {\n    c();\n}\n```");
        assert!(html.contains("class=\"language-rust\""));
        assert!(html.contains("if a &lt; b {\n    c();\n}</code></pre>"));
    }

    #[test]
    fn unsafe_content_is_neutralised() {
        assert_eq!(to_html("[x](javascript:alert)"), "<p>x</p>");
        assert!(!to_html("<script>alert(1)</script>").contains("<script"));
        assert!(!to_html("a <b onclick=\"x\">b</b>").contains("<b onclick"));
        assert_eq!(to_html("a<br>b"), "<p>a<br>b</p>");
    }

    #[test]
    fn images_need_a_web_url() {
        assert_eq!(
            to_html("![al*t*](https://e.com/i.png)"),
            "<p><img src=\"https://e.com/i.png\" alt=\"alt\"></p>"
        );
        assert_eq!(to_html("![local](./i.png)"), "<p>local</p>");
    }

    #[test]
    fn line_breaks_and_unicode_survive() {
        assert_eq!(to_html("Hi 👋\nthere é"), "<p>Hi 👋<br>there é</p>");
    }

    #[test]
    fn detects_rich_html_but_not_editor_html() {
        assert!(is_already_rich("<html><body><h2>Title</h2></body></html>"));
        assert!(is_already_rich("<a href=\"x\">y</a>"));
        assert!(!is_already_rich(
            "<html><body><div style=\"color:#000\"><span>## Title</span><br></div></body></html>"
        ));
        assert!(!is_already_rich("<body><pre>**x**</pre></body>"));
        assert!(is_already_rich(&to_html("- x")));
    }
}
