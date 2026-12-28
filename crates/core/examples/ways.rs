//! Is the trick worth something? Counts the same history in both ways, several times, and prints the middle times.
//!
//!   cargo run --release --example ways -- REPOSITORY [THREADS] [TIP] [TIMES]
use grepback_core::count::{count, Task, Way};
use grepback_core::skip::Skip;
use grepback_core::walk::{main_line, walk};
use grepback_core::{Error, Progress};
use grepback_git::refs::Repo;
use std::time::Instant;

fn main() -> Result<(), Error> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = Progress::new(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(1));
    let rounds = a.get(3).and_then(|n| n.parse().ok()).unwrap_or(5);
    for way in [Way::Differences, Way::EachVersion] {
        let mut times = vec![];
        let mut work = Default::default();
        for _ in 0..rounds {
            let repo = Repo::discover(a[0].as_ref())?;
            let start = Instant::now();
            let (line, _) = main_line(&repo, repo.resolve(a.get(2).map_or("HEAD", |s| s))?, |_| false)?;
            let walked = walk(&repo, &line, Skip::default(), Default::default(), &p)?;
            let walking = start.elapsed();
            let c = count(repo.store()?, walked, Task { way, ..Task::new(Skip::default()) }, &p)?;
            times.push((start.elapsed() - walking, walking));
            work = c.work;
        }
        times.sort();
        println!(
            "{way:?}, {} threads: counting {:.0?}, walking {:.0?}. {work:?}",
            p.threads,
            times[rounds / 2].0,
            times[rounds / 2].1
        );
    }
    Ok(())
}
