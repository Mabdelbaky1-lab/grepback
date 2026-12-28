//! Broken files. Whatever stands in them: no crash, no endless work, and never a wrong number without a word.

mod common;
use common::*;
use grepback_core::list::{List, Wish};
use grepback_core::Progress;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            files(&e.path(), out)
        } else {
            out.push(e.path())
        }
    }
}
fn all(l: &List) -> Result<Vec<Counts>, grepback_core::Error> {
    (0..l.steps() as u32).map(|k| l.counts(k, &Progress::new(1))).collect()
}

/// Changes a file, asks for everything, puts the file back.
fn attack(dir: &Path, target: &Path, dice: &mut Dice, wish: &Wish, good: &[Counts], told: &mut [usize; 2]) {
    let before = std::fs::read(target).unwrap();
    let mut bad = before.clone();
    match dice.to(5) {
        0 => bad.truncate(dice.to(before.len())),
        1 => {
            let (at, n) = (dice.to(bad.len()), 1 + dice.to(30));
            bad.iter_mut().skip(at).take(n).for_each(|b| *b = 0xFF);
        }
        2 => {
            let at = dice.to(bad.len());
            bad.insert(at, dice.to(256) as u8);
        }
        _ => {
            let at = dice.to(bad.len());
            bad[at] ^= 1 << dice.to(8);
        }
    }
    let _ = std::fs::remove_file(target);
    std::fs::write(target, &bad).unwrap();
    let start = Instant::now();
    let found = std::panic::catch_unwind(|| list(dir, wish).and_then(|l| all(&l)));
    let time = start.elapsed();
    std::fs::write(target, &before).unwrap();
    let what = target.display();
    let found = found.unwrap_or_else(|_| panic!("a crash after damage in {what}"));
    assert!(time < Duration::from_secs(5), "{time:?} after damage in {what}");
    match found {
        Ok(x) => {
            // The end of the history may be another one when a branch file is damaged; everything else must be equal.
            assert!(x == good, "a wrong number in silence after damage in {what}");
            told[0] += 1;
        }
        Err(e) => {
            assert!(!e.to_string().is_empty());
            told[1] += 1;
        }
    }
}

#[test]
fn damaged_repositories() {
    let mut dice = Dice(2026);
    for packed in [false, true] {
        let l = Lab::init(if packed { "hurt-pack" } else { "hurt-files" }, &[]);
        l.live(&mut dice, 14);
        if packed {
            l.git(&["repack", "-adfq"]);
            l.live(&mut dice, 5);
            l.git(&["repack", "-dq"]);
            l.git(&["multi-pack-index", "write"]);
        }
        let fresh = Wish { fresh: true, ..Wish::default() };
        let good = all(&right(&l.0, &fresh)).unwrap();
        let mut targets = vec![];
        files(&l.0.join(".git/objects"), &mut targets);
        targets.sort();
        assert!(!targets.is_empty());
        let mut told = [0; 2];
        for k in 0..1500 {
            attack(&l.0, &targets[k % targets.len()], &mut dice, &fresh, &good, &mut told);
        }
        println!(
            "packed: {packed}. The right answer in spite of the damage: {}, an error message: {}",
            told[0], told[1]
        );
    }
}

/// A damaged list is found by its checksums. It is made again, or the program says so.
#[test]
fn damaged_lists() {
    let mut dice = Dice(77);
    let l = Lab::init("hurt-list", &[]);
    l.live(&mut dice, 20);
    let good = all(&right(&l.0, &Wish::default())).unwrap();
    let mut told = [0; 2];
    for _ in 0..1500 {
        let mut targets = vec![];
        files(&l.0.join(".git/grepback"), &mut targets);
        let k = dice.to(targets.len());
        attack(&l.0, &targets[k], &mut dice, &Wish::default(), &good, &mut told);
        // What was made in the meantime may be used by nobody. Start from a good list again.
        list(&l.0, &Wish { fresh: true, ..Wish::default() }).unwrap();
        for t in targets {
            let _ = std::fs::remove_file(t);
        }
        list(&l.0, &Wish { fresh: true, ..Wish::default() }).unwrap();
    }
    println!("lists: right in spite of the damage {}, an error message {}", told[0], told[1]);
}
