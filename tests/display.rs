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
        let opts = Options {
            autolink: true,
            ..Options::default()
        };
        insta::assert_snapshot!(prepare(&html, &opts).html);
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
const GMAIL_SIGNATURE: &str = r#"<div class="gmail_signature"><div>Michael Johnson</div></div>"#;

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
                r#"Hello<span data-quote="">{header}</span><blockquote data-quote="">Quote</blockquote>"#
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
        r#"<p>Hello</p><div><span data-quote="">Le lun. à 17:02, &lt;<a href="mailto:hello@example.org">hello@example.org</a>&gt; a écrit&nbsp;:</span></div><blockquote data-quote="">Quote</blockquote>"#
    );
    // Several parents, one of which also holds the quote
    assert_eq!(
        marked(
            "<div>Hello<br>On 1 May 2019,</div><div>Michael wrote:<blockquote>Quote</blockquote></div>"
        ),
        r#"<div>Hello<span data-quote="">On 1 May 2019,</span></div><div data-quote="">Michael wrote:<blockquote>Quote</blockquote></div>"#
    );
    // A name that looks like a start doesn't end the search
    assert_eq!(
        marked("Hello<br>On 1 May 2019,<br>Le Roux wrote:"),
        r#"Hello<span data-quote="">On 1 May 2019,<br>Le Roux wrote:</span>"#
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
            format!(r#"Hello<span data-quote="">On {date}, Michael wrote:</span>"#)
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

#[test]
fn trims_the_end_of_the_message() {
    for (body, trimmed) in [
        ("", ""),
        ("<div></div>", ""),
        ("<div>Hello  &nbsp; </div>", "<div>Hello</div>"),
        ("<div>Hello<br>  <hr> <br></div>", "<div>Hello</div>"),
        (
            "<div><div>Hello <hr> </div> <br></div>",
            "<div><div>Hello</div></div>",
        ),
        (
            "<div><div>Hello </div><br clear=all><br>-- <br></div>",
            "<div><div>Hello</div></div>",
        ),
        (
            "<div><div>Hello</div> <p><!-- Extra --> <br></p> </div>",
            "<div><div>Hello</div></div>",
        ),
        (
            r#"<div>Hello <img src="cid:a">  <br></div>"#,
            r#"<div>Hello <img src="cid:a"></div>"#,
        ),
    ] {
        assert_eq!(marked(body), trimmed, "{body}");
    }
}

#[test]
fn trims_nothing_before_the_end() {
    for body in [
        "<div>Hello</div>",
        "<p>--<br>I use  <b>this</b> to focus</p>",
        "<div>Hello <pre>Hi, this is code  </pre></div>",
        r#"<div><img src="cid:a"><br><br>Cheers!<br>Michael</div>"#,
    ] {
        assert_eq!(marked(body), body);
    }
}

#[test]
fn trims_around_quotes_but_not_inside_them() {
    let quote = "<blockquote>Quote <br></blockquote>";
    let marked_quote = r#"<blockquote data-quote="">Quote <br></blockquote>"#;

    assert_eq!(
        marked(&format!(
            "<div>Hello <br><br></div> <div>{quote}<br>-- <br>{GMAIL_SIGNATURE} </div><br>"
        )),
        format!(
            "<div>Hello</div><div>{marked_quote}{}</div>",
            quoted(GMAIL_SIGNATURE)
        )
    );
}

fn autolinked(body: &str) -> String {
    let opts = Options {
        autolink: true,
        ..Options::default()
    };
    let html = prepare(body, &opts).html;
    html[html.find("<body>").unwrap() + 6..html.find("</body>").unwrap()].to_owned()
}

#[test]
fn autolinks_urls_and_emails() {
    for (text, href) in [
        ("hello@example.org", "mailto:hello@example.org"),
        ("example.com", "https://example.com"),
        (
            "example.co.uk/a?b=http://c",
            "https://example.co.uk/a?b=http://c",
        ),
        ("www.example.pt", "https://www.example.pt"),
        ("http://example.pt", "http://example.pt"),
        ("HTTPS://example.pt/a", "HTTPS://example.pt/a"),
    ] {
        assert_eq!(
            autolinked(&format!("<p>é &lt;{text}&gt; and ({text}).</p>")),
            format!(
                r#"<p>é &lt;<a href="{href}">{text}</a>&gt; and (<a href="{href}">{text}</a>).</p>"#
            )
        );
    }
    assert_eq!(
        autolinked("<p>example.com/?a=1&amp;b=2</p>"),
        r#"<p><a href="https://example.com/?a=1&amp;b=2">example.com/?a=1&amp;b=2</a></p>"#
    );
}

#[test]
fn autolink_stops_at_curly_quotes() {
    for (text, href) in [
        ("https://example.org/a", "https://example.org/a"),
        ("example.com", "https://example.com"),
        ("hello@example.org", "mailto:hello@example.org"),
    ] {
        let link = format!(r#"<a href="{href}">{text}</a>"#);
        assert_eq!(
            autolinked(&format!("<p>“{text}.” ‘{text}’ and {text}’s</p>")),
            format!("<p>“{link}.” ‘{link}’ and {link}’s</p>")
        );
    }
}

#[test]
fn autolink_leaves_other_text_alone() {
    for body in [
        "<p>See report.pdf, README.md or v1.2.The end.</p>",
        "<p>javascript://example.com/%0Aalert(1), ftp://example.com and file:///etc/passwd</p>",
        r#"<p><a href="https://example.org"><b>example.com</b></a></p>"#,
        "<p><textarea>example.com</textarea></p>",
        "<p>Hello</p><style>p { content: 'example.com'; }</style><script>'example.com'</script>",
        r#"<p><img alt="example.com" src="cid:a"></p>"#,
    ] {
        assert_eq!(autolinked(body), body);
    }

    let head = "<html><head><title>example.com</title></head><body>Hello</body></html>";
    let opts = Options {
        autolink: true,
        ..Options::default()
    };
    assert_eq!(prepare(head, &opts).html, head);
    assert_eq!(marked("<p>example.com</p>"), "<p>example.com</p>");
}

#[test]
fn autolink_keeps_quote_headers_intact() {
    assert_eq!(
        autolinked("<p>Hello</p><p>On 1 May 2019, hello@example.org wrote:</p>"),
        r#"<p>Hello</p><p><span data-quote="">On 1 May 2019, <a href="mailto:hello@example.org">hello@example.org</a> wrote:</span></p>"#
    );
}
