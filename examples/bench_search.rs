// Dev-only tool: indexes the given directories into a temporary database and times searches,
// so it never touches the real index.
// Run with: cargo run --release --example bench_search -- <dir>...
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Context, ensure};

#[path = "../src/database/mod.rs"]
#[expect(dead_code, reason = "the benchmark only uses part of the database API")]
mod database;
#[path = "../src/indexer/mod.rs"]
#[expect(
    dead_code,
    unused_imports,
    reason = "the benchmark only uses part of the indexer API"
)]
mod indexer;
#[path = "../src/search/mod.rs"]
mod search;
#[path = "../src/util.rs"]
mod util;

const RUNS: u32 = 50;

// A mix of file-name prefixes and content searches, from no matches to very common words.
const QUERIES: [&str; 20] = [
    "mod",
    "readme",
    "cargo",
    "listener",
    "timeout",
    "connection refused",
    "scrollbar",
    "ownership",
    "graceful shutdown",
    "semaphore",
    "regex literal",
    "borrow checker",
    "error handling",
    "async runtime",
    "thread pool",
    "buffer",
    "websocket",
    "return error",
    "test",
    "string",
];

fn main() -> anyhow::Result<()> {
    let dirs: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    ensure!(!dirs.is_empty(), "pass at least one directory to index");
    let exclude: HashSet<String> = [".git", "node_modules", "target"].map(String::from).into();

    let temp = tempfile::tempdir().context("failed to create a temporary directory")?;
    let db = database::Database::new(temp.path())?;
    let start = Instant::now();
    let errors = indexer::walk_dirs(&dirs, &exclude, &db);
    println!(
        "Indexed {} files in {:.1?} ({} errors)\n",
        db.get_all_file_ids()?.len(),
        start.elapsed(),
        errors.len()
    );

    let searcher = search::Searcher::new(&db);
    let mut all = Vec::new();
    println!(
        "{:<20} {:>6} {:>10} {:>10}",
        "query", "hits", "median", "max"
    );
    for query in QUERIES {
        let mut times = Vec::new();
        let mut hits = 0;
        for _ in 0..RUNS {
            let start = Instant::now();
            hits = searcher.search(query)?.len();
            times.push(start.elapsed());
        }
        times.sort_unstable();
        println!(
            "{query:<20} {hits:>6} {:>10.2?} {:>10.2?}",
            median(&times),
            max(&times)
        );
        all.extend(times);
    }

    all.sort_unstable();
    let total: Duration = all.iter().sum();
    let mean = total
        .checked_div(u32::try_from(all.len())?)
        .unwrap_or_default();
    println!(
        "\n{} searches: mean {mean:.2?}, median {:.2?}, max {:.2?}",
        all.len(),
        median(&all),
        max(&all)
    );
    Ok(())
}

fn median(sorted: &[Duration]) -> Duration {
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

fn max(sorted: &[Duration]) -> Duration {
    sorted.last().copied().unwrap_or_default()
}
