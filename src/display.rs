//! Prepares email HTML for display

use dom_query::{Document, Matcher, NodeRef};

use crate::dom::{is_emptyish, walk_backwards};

/// Replied-to messages and signatures
const QUOTE_SELECTORS: &[&str] = &[
    ".gmail_quote",
    "blockquote",
    ".gmail_signature",
    "signature",
];

#[derive(Debug, Default, Clone)]
pub struct Options {
    /// CSS to add at the end of `<head>`; inserted as is, so it must be trusted
    pub include_style: Option<String>,

    /// Viewport to use instead of the email's own, such as `width=device-width`
    pub force_viewport: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Prepared {
    /// A complete HTML document; not sanitised yet, so unsafe to render
    pub html: String,

    /// Whether any quote or signature was marked with `data-quote`
    pub found_quote: bool,
}

pub fn prepare(html: &str, opts: &Options) -> Prepared {
    // Content before a late `<head>` pushes that head's contents into the body
    let doc = Document::from(html);
    let head = doc.select_single("head");

    if let Some(viewport) = &opts.force_viewport {
        doc.select(r#"meta[name="viewport" i]"#).remove();
        head.append_html(r#"<meta name="viewport">"#);
        head.select(r#"meta[name="viewport"]"#)
            .set_attr("content", viewport);
    }

    if let Some(css) = &opts.include_style {
        head.append_html(format!("<style>{css}</style>"));
    }

    let found_quote = mark_quotes(&doc);

    Prepared {
        html: doc.html().into(),
        found_quote,
    }
}

/// Adds `data-quote` to the outermost quotes that end the message; a quote with
/// content after it is an inline quote, and stays unmarked
fn mark_quotes(doc: &Document) -> bool {
    // Otherwise a sender could have any part of the message collapsed
    doc.select("[data-quote]").remove_attr("data-quote");

    let Some(body) = doc.body() else {
        return false;
    };
    let matcher = Matcher::new(&QUOTE_SELECTORS.join(", ")).expect("selectors are valid");
    let is_quote = |node: &NodeRef| node.is_match(&matcher);
    let mut quotes = Vec::new();

    for node in walk_backwards(body, |n| is_quote(n) || is_invisible(n)) {
        if is_quote(&node) {
            quotes.push(node);
        } else if node.has_name("img") || node.is_text() && !is_emptyish(&node.text()) {
            // Everything before this is the visible message
            for quote in &quotes {
                quote.set_attr("data-quote", "");
            }
            return !quotes.is_empty();
        }
    }

    // Marking would leave nothing visible
    false
}

fn is_invisible(node: &NodeRef) -> bool {
    ["style", "script", "title"]
        .iter()
        .any(|name| node.has_name(name))
}
