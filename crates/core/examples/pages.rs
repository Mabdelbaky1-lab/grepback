//! Makes the page of a project twice, as one file and in parts, for `tools/parts.py compare`, and says how long each took:
//! cargo run --release --example pages -- REPOSITORY NEW_FOLDER [--public] [--threads N] [--most BYTES] [--least N] [--not PATH ...] [WORD ...]
use grepback_core::list::{List, Wish};
use grepback_core::page::{make, make_parts, Options};
use grepback_core::Progress;
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else { return Err("REPOSITORY NEW_FOLDER".into()) };
    let mut o = Options { name: "proof".into(), most: 24_000_000, ..Options::default() };
    let mut p = Progress::default();
    let mut wish = Wish::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--public" => o.public = true,
            "--most" => o.most = args.next().unwrap_or_default().parse()?,
            "--least" => o.least = args.next().unwrap_or_default().parse()?,
            "--threads" => p = Progress::new(args.next().unwrap_or_default().parse()?),
            "--not" => wish.not.push(args.next().unwrap_or_default()),
            _ => o.start.push(a),
        }
    }
    let to = Path::new(&to);
    std::fs::create_dir(to)?;
    std::fs::create_dir(to.join("parts"))?;
    let time = Instant::now();
    let l = List::open(Path::new(&from), &wish, &p)?;
    println!("list: {} changes, {:.2} s", l.steps(), time.elapsed().as_secs_f64());
    let time = Instant::now();
    let one = make(&l, &o, &p)?;
    println!("one file: {} KB, {:.2} s", one.len() >> 10, time.elapsed().as_secs_f64());
    std::fs::write(to.join("one.page"), one)?;
    let time = Instant::now();
    let parts = make_parts(&l, &o, &p)?;
    println!("parts: {:.2} s", time.elapsed().as_secs_f64());
    for (name, data) in &parts {
        println!("  {name} {}", data.len());
        std::fs::write(to.join("parts").join(name), data)?;
    }
    Ok(())
}
