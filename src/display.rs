//! Prepares email HTML for display

use dom_query::Document;

#[derive(Debug, Default, Clone)]
pub struct Options {}

#[derive(Debug, Clone)]
pub struct Prepared {
    /// A complete HTML document; not sanitised yet, so unsafe to render
    pub html: String,
}

pub fn prepare(html: &str, _opts: &Options) -> Prepared {
    let doc = Document::from(html);

    Prepared {
        html: doc.html().into(),
    }
}
