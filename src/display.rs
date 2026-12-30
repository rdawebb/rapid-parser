//! Prepares email HTML for display

use std::sync::LazyLock;

use dom_query::{Document, Matcher, NodeRef};
use linkify::{LinkFinder, LinkKind};
use regex::Regex;

use crate::dom::{is_emptyish, is_textish, walk_backwards};

/// Replied-to messages and signatures
const QUOTE_SELECTORS: &[&str] = &[
    ".gmail_quote",
    "blockquote",
    ".gmail_signature",
    "signature",
];

/// TLDs recognised in bare domains; short list to avoid treating filenames as links
const BARE_DOMAIN_TLDS: &[&str] = &["com", "net", "org", "edu", "gov", "co", "io", "uk", "eu"];

/// Always end an address, though `linkify` only stops at straight quotes
const CURLY_QUOTES: [char; 4] = ['“', '”', '‘', '’'];

/// Start of a line such as "On Friday, Michael Johnson <hello@example.org> wrote:"
static HEADER_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?xi) ^\s* (
            On            # English
            | Le          # French
            | W\ dniu     # Polish
            | Op          # Dutch
            | Am          # German
            | På          # Norwegian
            | Den         # Swedish, Danish
            | Em          # Portuguese
            | El          # Spanish
        ) \s",
    )
    .expect("regex is valid")
});

static HEADER_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?xi) \s (
            wrote | sent                        # English
            | a\ écrit                          # French
            | napisał                           # Polish
            | schreef | verzond | geschreven    # Dutch
            | schrieb                           # German
            | skrev                             # Norwegian, Swedish
            | escreveu                          # Portuguese
            | escribió                          # Spanish
        ) \s?:?\s*$",
    )
    .expect("regex is valid")
});

/// Real headers always have one of these
static HEADER_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
            \b\d{4}\b                              # Year
            | \b\d{1,2}[:h]\d{2}\b                 # Time
            | \b\d{1,2}[/.-]\d{1,2}[/.-]\d{2}\b    # Day and month in either order, short year",
    )
    .expect("regex is valid")
});

/// The longest header in the httpd-dev archive has fewer than this; increase if
/// real headers are ever missed
const MAX_HEADER_CHARS: usize = 200;

#[derive(Debug, Default, Clone)]
pub struct Options {
    /// Turn web and email addresses in the text into links
    pub autolink: bool,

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
    ///
    /// Show expanded quotes with `[data-quote] { display: block }`, as they may be
    /// inline and the line break before them is trimmed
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

    if opts.autolink {
        autolink(&doc);
    }

    let found_quote = mark_quotes(&doc);
    trim_end(&doc);

    Prepared {
        html: doc.html().into(),
        found_quote,
    }
}

fn autolink(doc: &Document) {
    let Some(body) = doc.body() else {
        return;
    };
    let mut finder = LinkFinder::new();
    finder.url_must_have_scheme(false);
    let is_skipped = |n: &NodeRef| is_invisible(n) || n.has_name("a") || n.has_name("textarea");

    for node in walk_backwards(body, is_skipped).filter(NodeRef::is_text) {
        let text = node.text();
        let mut links = Vec::new();
        let mut part_start = 0;
        for part in text.split_inclusive(CURLY_QUOTES) {
            for link in finder.links(part.trim_end_matches(CURLY_QUOTES)) {
                if let Some(href) = link_href(link.as_str(), link.kind()) {
                    links.push((part_start + link.start(), link.as_str(), href));
                }
            }
            part_start += part.len();
        }
        if links.is_empty() {
            continue;
        }

        let mut end = 0;
        for (start, address, href) in links {
            if start > end {
                node.insert_before(&doc.tree.new_text(&text[end..start]));
            }
            let link = doc.tree.new_element("a");
            link.set_attr("href", &href);
            link.append_child(&doc.tree.new_text(address));
            node.insert_before(&link);
            end = start + address.len();
        }
        if end < text.len() {
            node.insert_before(&doc.tree.new_text(&text[end..]));
        }
        node.remove_from_parent();
    }
}

fn link_href(text: &str, kind: &LinkKind) -> Option<String> {
    let starts_with = |prefix: &str| {
        text.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };

    if *kind == LinkKind::Email {
        return Some(format!("mailto:{text}"));
    }
    // `linkify` accepts any scheme, including `javascript://`
    if ["http://", "https://"].into_iter().any(starts_with) {
        return Some(text.to_owned());
    }
    let (_, tld) = text.split(['/', ':', '?', '#']).next()?.rsplit_once('.')?;
    let is_domain =
        starts_with("www.") || BARE_DOMAIN_TLDS.iter().any(|t| t.eq_ignore_ascii_case(tld));
    is_domain.then(|| format!("https://{text}"))
}

/// Adds `data-quote` to the outermost quotes that end the message, and to the
/// "On … wrote:" line before them; a quote with content after it is an inline
/// quote, and stays unmarked
fn mark_quotes(doc: &Document) -> bool {
    // Otherwise a sender could have any part of the message collapsed
    doc.select("[data-quote]").remove_attr("data-quote");

    let Some(body) = doc.body() else {
        return false;
    };
    let matcher = Matcher::new(&QUOTE_SELECTORS.join(", ")).expect("selectors are valid");
    let is_quote = |node: &NodeRef| node.is_match(&matcher);
    let mut nodes = walk_backwards(body, |n| is_quote(n) || is_invisible(n));
    let mut quotes = Vec::new();

    let last_content = loop {
        match nodes.next() {
            Some(node) if is_quote(&node) => quotes.push(node),
            Some(node) if is_content(&node) => break node,
            Some(_) => {}
            // Marking would leave nothing visible
            None => return false,
        }
    };

    let header = find_quote_header(last_content, nodes.by_ref().take_while(|n| !is_quote(n)));
    if header.is_some() && !nodes.any(|n| is_quote(&n) || is_content(&n)) {
        return false;
    }

    for quote in &quotes {
        quote.set_attr("data-quote", "");
    }
    if let Some(header) = &header {
        mark_quote_header(doc, header);
    }
    header.is_some() || !quotes.is_empty()
}

/// Returns the nodes of an "On … wrote:" line in document order, if `last` ends
/// one; `before` are the nodes before `last`, nearest first; the line must be
/// short and have a date, so ordinary sentences aren't collapsed
fn find_quote_header<'a>(
    last: NodeRef<'a>,
    before: impl Iterator<Item = NodeRef<'a>>,
) -> Option<Vec<NodeRef<'a>>> {
    if !last.is_text() || !HEADER_END.is_match(&last.text()) {
        return None;
    }
    let mut header: Vec<NodeRef> = Vec::new();
    let mut text = String::new();

    for node in std::iter::once(last).chain(before) {
        // A parent covers its children
        while header
            .pop_if(|n| n.parent().is_some_and(|p| p.id == node.id))
            .is_some()
        {}
        header.push(node);

        if !node.is_text() || node.text().trim().is_empty() {
            continue;
        }
        text = format!("{} {text}", node.text().trim());
        if text.trim().chars().count() > MAX_HEADER_CHARS {
            return None;
        }
        if HEADER_START.is_match(&text) && HEADER_DATE.is_match(&text) {
            header.reverse();
            return Some(header);
        }
    }
    None
}

fn mark_quote_header(doc: &Document, header: &[NodeRef]) {
    let adjacent = |a: &NodeRef, b: &NodeRef| a.next_sibling().is_some_and(|n| n.id == b.id);

    for run in header.chunk_by(adjacent) {
        // Text can't hold the attribute; without text these can be table cells,
        // which can't go in a span
        if run.iter().any(is_content) {
            let span = doc.tree.new_element("span");
            span.set_attr("data-quote", "");
            run[0].insert_before(&span);
            for node in run {
                span.append_child(node);
            }
        } else {
            for node in run {
                node.set_attr("data-quote", "");
            }
        }
    }

    // Part of the header can share its parent with a quote
    doc.select("[data-quote] [data-quote]")
        .remove_attr("data-quote");
}

/// Removes blank space from the end of the visible message, which may be before
/// or between marked quotes
fn trim_end(doc: &Document) {
    let Some(body) = doc.body() else {
        return;
    };
    let is_marked = |node: &NodeRef| node.has_attr("data-quote");

    for node in walk_backwards(body, |n| is_marked(n) || !is_textish(n)) {
        if is_marked(&node) {
            continue;
        }
        if node.is_text() {
            let text = node.text();
            if !is_emptyish(&text) {
                node.set_text(text.trim_end());
                return;
            }
        } else if !node.is_comment() {
            if !is_textish(&node) {
                return;
            }
            // Still holds a marked quote
            if node.id == body.id || node.first_child().is_some() {
                continue;
            }
        }
        node.remove_from_parent();
    }
}

/// Whether the node itself shows something, whatever its children hold
fn is_content(node: &NodeRef) -> bool {
    node.has_name("img") || node.is_text() && !is_emptyish(&node.text())
}

fn is_invisible(node: &NodeRef) -> bool {
    ["style", "script", "title"]
        .iter()
        .any(|name| node.has_name(name))
}
