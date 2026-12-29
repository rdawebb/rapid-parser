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
