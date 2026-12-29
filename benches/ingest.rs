//! Current ingestion throughput over the corpora in `datasets/` (see its
//! README); `cargo bench --bench ingest [mbox|enron]`; skips absent corpora.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mail_parser::{MessageBuffers, MessageParser};
use rapid_parser::{read_mbox, record, write_ndjson};

const RUNS: usize = 3;

fn main() -> io::Result<()> {
    let filter = std::env::args().skip(1).find(|a| !a.starts_with("--"));
    let wanted = |name: &str| filter.as_deref().is_none_or(|f| name.contains(f));
    let datasets = Path::new(env!("CARGO_MANIFEST_DIR")).join("datasets");

    let name = "mbox read_mbox+ndjson";
    let mbox = datasets.join("httpd-dev.mbox");
    if !mbox.is_file() {
        println!("skip mbox: no {}", mbox.display());
    } else if wanted(name) {
        let bytes = fs::metadata(&mbox)?.len() as usize;
        run(name, bytes, || {
            let mut n = 0;
            read_mbox(&mbox, |r| {
                n += 1;
                write_ndjson([r], io::sink())
            })?;
            Ok(n)
        })?;
    }

    // From memory: opening 517k files would hide the parser
    let name = "enron mem parse_with+ndjson";
    let enron = datasets.join("maildir");
    if !enron.is_dir() {
        println!("skip enron: no {}", enron.display());
    } else if wanted(name) {
        let mut paths = Vec::new();
        walk(&enron, &mut paths)?;
        paths.sort();
        let raws = paths.iter().map(fs::read).collect::<io::Result<Vec<_>>>()?;
        let parser = MessageParser::default();
        run(name, raws.iter().map(Vec::len).sum(), || {
            let mut buffers = MessageBuffers::new();
            for raw in &raws {
                if let Some(m) = parser.parse_with(raw, &mut buffers) {
                    write_ndjson([record(&m)], io::sink())?;
                    buffers = m.into_buffers();
                }
            }
            Ok(raws.len())
        })?;
    }
    Ok(())
}

/// Prints the best of `RUNS` runs of `f`, which returns its message count
fn run(name: &str, bytes: usize, f: impl Fn() -> io::Result<usize>) -> io::Result<()> {
    let (mut best, mut n) = (Duration::MAX, 0);
    for _ in 0..RUNS {
        let t = Instant::now();
        n = f()?;
        best = best.min(t.elapsed());
    }
    let s = best.as_secs_f64();
    println!(
        "{name:<28} {n:>7} msgs {:>9.0} msg/s {:>7.1} MB/s",
        n as f64 / s,
        bytes as f64 / s / 1e6
    );
    Ok(())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue; // .DS_Store, etc.
        } else if entry.file_type()?.is_dir() {
            walk(&entry.path(), out)?;
        } else {
            out.push(entry.path());
        }
    }
    Ok(())
}
