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
