//! Markdown to HTML that survives pasting into Office, Teams and Google editors.
//! Those editors drop stylesheets, so all styling is inline.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

const MONO: &str = "font-family:Consolas,'Courier New',monospace";
const CELL: &str = "border:1px solid #bfbfbf;padding:4px 8px";
/// Editors disagree on default block margins (Teams and Outlook often use none),
/// so margins are zeroed and gaps are written as real empty paragraphs.
const NO_MARGIN: &str = "margin-top:0;margin-bottom:0";
const SPACER: &str = "<p style=\"margin-top:0;margin-bottom:0\">&nbsp;</p>";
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

/// Whether a blank line sits just before `start`. Quote markers count as blank.
fn blank_line_before(markdown: &str, start: usize) -> bool {
    markdown[..start]
        .chars()
        .rev()
        .take_while(|c| c.is_whitespace() || *c == '>')
        .filter(|c| *c == '\n')
        .count()
        >= 2
}

/// The previous sibling block inside a container (document, quote, list item).
#[derive(Clone, Copy, PartialEq)]
enum Previous {
    Nothing,
    Heading,
    Block,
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

    // One entry per open container, innermost last.
    let mut siblings = vec![Previous::Nothing];

    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        let block = match &event {
            Event::Start(Tag::Heading { .. }) => Some(Previous::Heading),
            Event::Start(
                Tag::Paragraph
                | Tag::BlockQuote(_)
                | Tag::CodeBlock(_)
                | Tag::List(_)
                | Tag::Table(_)
                | Tag::HtmlBlock,
            )
            | Event::Rule => Some(Previous::Block),
            _ => None,
        };
        if let (Some(block), Some(previous)) = (block, siblings.last_mut()) {
            // A heading always gets a gap above and never one below.
            let gap = match *previous {
                Previous::Nothing | Previous::Heading => false,
                Previous::Block => {
                    block == Previous::Heading || blank_line_before(markdown, range.start)
                }
            };
            if gap {
                out.push_str(SPACER);
            }
            *previous = block;
        }
        match &event {
            Event::Start(Tag::BlockQuote(_) | Tag::Item) => siblings.push(Previous::Nothing),
            Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => {
                siblings.pop();
            }
            _ => {}
        }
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
                Tag::Paragraph => out.push_str(&format!("<p style=\"{NO_MARGIN}\">")),
                Tag::Heading { level, .. } => out.push_str(&format!("<{level} style=\"{NO_MARGIN}\">")),
                Tag::BlockQuote(_) => out.push_str(&format!(
                    "<blockquote style=\"{NO_MARGIN};border-left:3px solid #c8c8c8;margin-left:0;padding-left:12px;color:#555555\">",
                )),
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
                        "<pre style=\"{NO_MARGIN};{MONO};background-color:#f2f2f2;padding:8px\"><code{class} style=\"{MONO}\">"
                    ));
                }
                Tag::List(None) => out.push_str(&format!("<ul style=\"{NO_MARGIN}\">")),
                Tag::List(Some(1)) => out.push_str(&format!("<ol style=\"{NO_MARGIN}\">")),
                Tag::List(Some(n)) => out.push_str(&format!("<ol start=\"{n}\" style=\"{NO_MARGIN}\">")),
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
    use super::to_html as styled;
    use super::*;

    /// Drops the margin styling so tests read as plain structure.
    fn to_html(markdown: &str) -> String {
        styled(markdown).replace(&format!(" style=\"{NO_MARGIN}\""), "")
    }

    const GAP: &str = "<p>&nbsp;</p>";

    #[test]
    fn blank_lines_become_gaps() {
        assert_eq!(
            to_html("a\n\nb\n\n\n\nc"),
            format!("<p>a</p>{GAP}<p>b</p>{GAP}<p>c</p>")
        );
        assert_eq!(to_html("a\r\n\r\nb"), format!("<p>a</p>{GAP}<p>b</p>"));
        assert_eq!(to_html("a\n- b"), "<p>a</p><ul><li>b</li></ul>");
        assert_eq!(
            to_html("a\n\n- b\n\nc"),
            format!("<p>a</p>{GAP}<ul><li>b</li></ul>{GAP}<p>c</p>")
        );
        assert_eq!(to_html("\n\na\n\n"), "<p>a</p>");
    }

    #[test]
    fn headings_have_a_gap_above_only() {
        assert_eq!(
            to_html("# T\n\na\n## U\nb"),
            format!("<h1>T</h1><p>a</p>{GAP}<h2>U</h2><p>b</p>")
        );
    }

    #[test]
    fn gaps_inside_quotes_and_list_items() {
        assert!(to_html("> a\n>\n> b").contains(&format!("<p>a</p>{GAP}<p>b</p>")));
        assert_eq!(
            to_html("- a\n\n  b\n\n- c"),
            format!("<ul><li><p>a</p>{GAP}<p>b</p></li><li><p>c</p></li></ul>")
        );
    }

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
