//! `prepare` on Tempo's benchmark emails, as in its `message-splitter.ts`;
//! `cargo bench --features display --bench prepare`.

use criterion::{Criterion, criterion_group, criterion_main};
use rapid_parser::{Options, prepare};

fn emails(c: &mut Criterion) {
    let opts = Options::default();
    // Sizes 1 to 3 grow roughly linearly, so their times should too
    for (name, html) in [
        (
            "marketing",
            include_str!("../tests/fixtures/html/marketing-gmail.html"),
        ),
        (
            "size 1",
            include_str!("../tests/fixtures/html/basic-lorem-gmail.html"),
        ),
        (
            "size 2",
            include_str!("../tests/fixtures/html/basic-lorem-gmail-replied-x1.html"),
        ),
        (
            "size 3",
            include_str!("../tests/fixtures/html/basic-lorem-gmail-replied-x2.html"),
        ),
    ] {
        c.bench_function(&format!("prepare/{name}"), |b| {
            b.iter(|| prepare(html, &opts))
        });
    }
}

criterion_group!(benches, emails);
criterion_main!(benches);
