//! Prepares email HTML for display

use dom_query::Document;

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

    Prepared {
        html: doc.html().into(),
    }
}
