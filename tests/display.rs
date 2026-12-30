//! A snapshot of the prepared HTML of every fixture. Tempo's own results sit
//! next to its inputs as `*.output-*.html`, for review only.
#![cfg(feature = "display")]

use rapid_parser::{Options, prepare};

#[test]
fn prepared_fixtures() {
    insta::glob!("fixtures/html/*.html", |path| {
        if path.to_string_lossy().contains(".output-") {
            return;
        }
        let html = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(prepare(&html, &Options::default()).html);
    });
}

fn with_viewport(html: &str) -> String {
    let opts = Options {
        force_viewport: Some("width=device-width".into()),
        ..Options::default()
    };
    prepare(html, &opts).html
}

#[test]
fn force_viewport_adds_a_missing_viewport() {
    let expected = r#"<html><head><meta name="viewport" content="width=device-width"></head><body><div>Hello</div></body></html>"#;

    for html in [
        "<html><head></head><div>Hello</div></html>",
        "<html><div>Hello</div></html>",
        "<div>Hello</div>",
    ] {
        assert_eq!(with_viewport(html), expected, "{html}");
    }
}

#[test]
fn force_viewport_replaces_every_existing_viewport() {
    assert_eq!(
        with_viewport(
            r#"<head><meta name="viewport" content="width=1"><meta name="Viewport" content="width=320"></head><div><meta name="viewport" content="width=2"><p>Hello</p></div>"#
        ),
        r#"<html><head><meta name="viewport" content="width=device-width"></head><body><div><p>Hello</p></div></body></html>"#
    );
}

#[test]
fn include_style_goes_after_existing_styles() {
    let opts = Options {
        include_style: Some(".a > .b { color: black; }".into()),
        ..Options::default()
    };

    assert_eq!(
        prepare("<div>Hello</div>", &opts).html,
        "<html><head><style>.a > .b { color: black; }</style></head><body><div>Hello</div></body></html>"
    );
    assert_eq!(
        prepare(
            "<head><style>p { color: red; }</style></head><div>Hello</div>",
            &opts
        )
        .html,
        "<html><head><style>p { color: red; }</style><style>.a > .b { color: black; }</style></head><body><div>Hello</div></body></html>"
    );
}

const GMAIL_QUOTE: &str = r#"<div class="gmail_quote"><div class="gmail_attr">On Tue, Dec 31, 2019 at 12:08 AM Michael Johnson &lt;<a href="mailto:hello@example.org">hello@example.org</a>&gt; wrote:<br></div><blockquote class="gmail_quote"><p>Replied message</p></blockquote></div>"#;
const GMAIL_SIGNATURE: &str =
    r#"<br>-- <br><div class="gmail_signature"><div>Michael Johnson</div></div>"#;

/// Prepares a body, and checks that `found_quote` agrees with the markup
fn marked(body: &str) -> String {
    let prepared = prepare(body, &Options::default());
    assert_eq!(prepared.found_quote, prepared.html.contains("data-quote"));

    prepared
        .html
        .strip_prefix("<html><head></head><body>")
        .and_then(|html| html.strip_suffix("</body></html>"))
        .unwrap()
        .to_owned()
}

/// `html` with `data-quote` on its outermost element, as `marked` returns it
fn quoted(html: &str) -> String {
    html.replacen(r#"">"#, r#"" data-quote="">"#, 1)
}

#[test]
fn marks_quotes_and_signatures() {
    let quote = GMAIL_QUOTE;
    let signature = GMAIL_SIGNATURE;

    assert_eq!(marked("<p>Hello</p>"), "<p>Hello</p>");
    assert_eq!(
        marked(&format!("<div><p>Hello</p>{quote}</div>")),
        format!("<div><p>Hello</p>{}</div>", quoted(quote))
    );
    assert_eq!(
        marked(&format!("<div><p>Hello</p>{quote}{signature}</div>")),
        format!(
            "<div><p>Hello</p>{}{}</div>",
            quoted(quote),
            quoted(signature)
        )
    );
}

#[test]
fn keeps_inline_quotes() {
    let inline = "<blockquote>Here is an inline quote</blockquote>";

    for reply in ["<p>Hope you liked it</p>", r#"<img src="cid:a">"#] {
        assert_eq!(
            marked(&format!("<div>{inline}{reply}{GMAIL_QUOTE}</div>")),
            format!("<div>{inline}{reply}{}</div>", quoted(GMAIL_QUOTE))
        );
    }
}

#[test]
fn marks_nothing_when_nothing_would_stay_visible() {
    for before in ["", "<style>p { color: red; }</style>", "<p> &nbsp;</p>"] {
        let html = prepare(
            &format!("<div>{before}{GMAIL_QUOTE}</div>"),
            &Options::default(),
        );
        assert!(!html.found_quote, "{before}");
        assert!(!html.html.contains("data-quote"), "{before}");
    }
}

#[test]
fn drops_the_senders_own_quote_marks() {
    assert_eq!(marked("<p data-quote>Pay up</p>"), "<p>Pay up</p>");
}
