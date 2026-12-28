//! Shows which words of a history are kept out of a page because they stood as a password. For people who check the rules.
//! `cargo run --release --example hidden REPOSITORY`
use grepback_core::ask::Life;
fn main() -> Result<(), grepback_core::Error> {
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    let p = grepback_core::Progress::default();
    let l = grepback_core::list::List::open(dir.as_ref(), &Default::default(), &p)?;
    let start = std::time::Instant::now();
    let mut all: Vec<_> = l.secret_words(&p)?.into_iter().map(|w| String::from_utf8_lossy(&w).into_owned()).collect();
    println!("{} words in {:?}", all.len(), start.elapsed());
    all.sort();
    for w in all {
        println!("{:>8}  {w}", Life::of(&l.word(&w)?).peak.1);
    }
    Ok(())
}
