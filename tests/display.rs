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
    for before in [
        "",
        "<style>p { color: red; }</style>",
        "<p> &nbsp;</p>",
        "<p>On 1 May 2019, Michael Johnson wrote:</p>",
    ] {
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

#[test]
fn marks_quote_headers_in_every_language() {
    for header in [
        "On Tue, Dec 31, 2019 at 12:08 AM, Michael Johnson wrote:",
        "On Tue, Dec 31, 2019 at 12:08 AM, Michael Johnson sent:",
        "Le lun. 26 janvier 2019 à 17:02, Michael Johnson a écrit&nbsp;:",
        "W dniu 26.01.2019 o 17:02, Michael Johnson napisał:",
        "Op 26 jan. 2019 om 17:02 heeft Michael Johnson geschreven:",
        "Am 26.01.2019 um 17:02 schrieb",
        "På 26. januar 2019 kl. 17:02, Michael Johnson skrev:",
        "Den 26 januari 2019 17:02, Michael Johnson skrev:",
        "Em 26 de jan. de 2019 às 17:02, Michael Johnson escreveu:",
        "El 26 ene. 2019 a las 17:02, Michael Johnson escribió:",
    ] {
        assert_eq!(
            marked(&format!("Hello<br>{header}<blockquote>Quote</blockquote>")),
            format!(
                r#"Hello<br><span data-quote="">{header}</span><blockquote data-quote="">Quote</blockquote>"#
            )
        );
    }
}

#[test]
fn marks_a_quote_header_split_across_elements() {
    // One parent
    assert_eq!(
        marked(
            r#"<p>Hello</p><div>Le lun. à 17:02, &lt;<a href="mailto:hello@example.org">hello@example.org</a>&gt; a écrit&nbsp;:<br></div><blockquote>Quote</blockquote>"#
        ),
        r#"<p>Hello</p><div><span data-quote="">Le lun. à 17:02, &lt;<a href="mailto:hello@example.org">hello@example.org</a>&gt; a écrit&nbsp;:</span><br></div><blockquote data-quote="">Quote</blockquote>"#
    );
    // Several parents, one of which also holds the quote
    assert_eq!(
        marked(
            "<div>Hello<br>On 1 May 2019,</div><div>Michael wrote:<blockquote>Quote</blockquote></div>"
        ),
        r#"<div>Hello<br><span data-quote="">On 1 May 2019,</span></div><div data-quote="">Michael wrote:<blockquote>Quote</blockquote></div>"#
    );
    // A name that looks like a start doesn't end the search
    assert_eq!(
        marked("Hello<br>On 1 May 2019,<br>Le Roux wrote:"),
        r#"Hello<br><span data-quote="">On 1 May 2019,<br>Le Roux wrote:</span>"#
    );
    // Table cells stay direct children of their row
    assert_eq!(
        marked(
            "Hello<table><tbody><tr><td>On Tuesday,</td><td>1 May 2019,</td><td>Michael wrote:</td></tr></tbody></table>"
        ),
        r#"Hello<table><tbody><tr><td><span data-quote="">On Tuesday,</span></td><td data-quote="">1 May 2019,</td><td data-quote="">Michael wrote:</td></tr></tbody></table>"#
    );
}

#[test]
fn marks_a_quote_header_that_ends_the_email() {
    assert_eq!(
        marked(
            "<div>Hello</div><blockquote>Quote</blockquote><div>On December 3, 2019 at 05:01, Peter Johnson wrote:</div>"
        ),
        r#"<div>Hello</div><blockquote>Quote</blockquote><div><span data-quote="">On December 3, 2019 at 05:01, Peter Johnson wrote:</span></div>"#
    );
}

#[test]
fn only_marks_whole_quote_headers() {
    // No start, or a quote in between
    for body in [
        "<p>Hello</p><p>This is what Michael wrote:</p>",
        "<p>On 1 May 2019</p><blockquote>Quote</blockquote><p>is what Michael wrote:</p>",
    ] {
        assert_eq!(marked(body), body);
        assert_eq!(
            marked(&format!("{body}{GMAIL_QUOTE}")),
            format!("{body}{}", quoted(GMAIL_QUOTE))
        );
    }
}

#[test]
fn quote_headers_need_a_date_or_time() {
    for date in [
        "26/01/19",
        "1/26/19",
        "26/01/2019",
        "1/26/2019",
        "26.01.19",
        "26-01-19",
        "2019-01-26",
        "Tuesday 17:02",
        "Tuesday 17h02",
    ] {
        assert_eq!(
            marked(&format!("Hello<br>On {date}, Michael wrote:")),
            format!(r#"Hello<br><span data-quote="">On {date}, Michael wrote:</span>"#)
        );
    }

    for body in [
        "<p>Hello</p><p>Am I right about this?</p><p>Please see what I sent</p>",
        "<p>Hello</p><p>On our 24-7 line, 1/2 of callers ask what you wrote:</p>",
    ] {
        assert_eq!(marked(body), body);
    }
}

#[test]
fn quote_headers_are_short() {
    let body = format!(
        "<p>Hello</p><p>On 1 May 2019 we met.</p><p>{}</p><p>This is what Michael wrote:</p>",
        "They want a refund. ".repeat(10)
    );
    assert_eq!(marked(&body), body);
}
