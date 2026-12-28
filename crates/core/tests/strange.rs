//! Repositories of every kind that git makes. The list is compared with git at every single step.

mod common;
use common::*;
use grepback_core::ask::{How, Kind, Life};
use grepback_core::count::Way;
use grepback_core::list::Wish;
use grepback_core::skip::{Reason, Skip};
use grepback_core::story::Still;
use grepback_core::words::Needle;
use grepback_core::{Error, Progress};

fn wish() -> Wish {
    Wish::default()
}

#[test]
fn single_files_packs_and_both_kinds_of_names() {
    for (k, format) in ["sha1", "sha256"].into_iter().enumerate() {
        let l = Lab::init(&format!("kinds-{format}"), &[&format!("--object-format={format}")]);
        let mut dice = Dice(11 + k as u64);
        l.live(&mut dice, 25);
        right(&l.0, &wish());
        // Everything in one pack with long chains.
        l.git(&["repack", "-adfq", "--depth=50", "--window=50"]);
        let fresh = || Wish { fresh: true, prove: true, ..wish() };
        right(&l.0, &fresh());
        // Differences that name their base.
        l.git(&["-c", "repack.useDeltaBaseOffset=false", "repack", "-adfq"]);
        right(&l.0, &fresh());
        right(&l.0, &Wish { way: Some(Way::EachVersion), ..fresh() });
        // More packs, single files, one table over all packs, no `.rev`.
        l.live(&mut dice, 8);
        l.git(&["repack", "-dq"]);
        l.live(&mut dice, 5);
        l.git(&["repack", "-dq"]);
        l.live(&mut dice, 3);
        right(&l.0, &wish());
        right(&l.0, &fresh());
        l.git(&["multi-pack-index", "write"]);
        assert!(right(&l.0, &fresh()).repo.store().unwrap().has_midx());
        for f in std::fs::read_dir(l.0.join(".git/objects/pack")).unwrap().flatten() {
            if f.path().extension().is_some_and(|e| e == "rev") {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
        l.git(&["pack-refs", "--all"]);
        right(&l.0, &fresh());
        // Not squeezed at all, and squeezed as much as possible.
        l.git(&["-c", "pack.compression=0", "repack", "-adfFq"]);
        right(&l.0, &fresh());
        l.git(&["-c", "pack.compression=9", "repack", "-adfFq"]);
        // The old form of the index.
        l.git(&["-c", "pack.indexVersion=1", "repack", "-adfq"]);
        right(&l.0, &fresh());
    }
}

/// A data file crosses a limit and comes back under it. Its words must not look as if they had died and returned.
#[test]
fn left_out_for_the_whole_stay() {
    let l = Lab::init("stays", &[]);
    let small = b"Shenzhen one\nShenzhen two\n".to_vec();
    let big = |n: usize| [&small[..], &vec![b'x'; n], b"\n"].concat();
    l.write("code.py", b"Shenzhen()\n");
    l.write("names.dat", &small);
    l.write("pic.txt", b"Shenzhen\n");
    l.commit("start");
    // Every step alone, so that the list grows piece by piece and has to notice what older pieces counted.
    right(&l.0, &wish());
    let steps: [(&str, Option<Vec<u8>>); 9] = [
        ("names.dat", Some(big(10))),
        ("names.dat", Some(big(6000))),
        ("names.dat", Some(big(20))),
        ("pic.txt", Some(b"\0Shenzhen".to_vec())),
        ("names.dat", None),
        ("names.dat", Some(small.clone())),
        ("pic.txt", Some(b"Shenzhen Shenzhen".to_vec())),
        ("names.dat", Some(big(5001))),
        ("names.dat", Some(small.clone())),
    ];
    for (k, (path, text)) in steps.into_iter().enumerate() {
        match text {
            Some(t) => l.write(path, &t),
            None => std::fs::remove_file(l.0.join(path)).unwrap(),
        }
        l.commit(&format!("step {k}"));
        right(&l.0, &wish());
    }
    let p = Progress::new(2);
    for w in [wish(), Wish { fresh: true, ..wish() }] {
        let list = right(&l.0, &w);
        // Only the word in the code is left: one life without a break. The same for a piece of text.
        assert_eq!(list.word("Shenzhen").unwrap(), [(0, 1)]);
        assert_eq!(list.find("Shenzhen(", How::Exact, &p).unwrap().hits, [(0, 1)]);
        assert_eq!(list.word("one").unwrap(), []);
        // Not counted is not the same as not there: a search in the files would find it.
        assert_eq!(list.still(&Needle::new("one")).unwrap(), Still::There(Some(1), "names.dat".into()));
        assert_eq!(list.still(&Needle::new("Shenzhen")).unwrap(), Still::There(Some(4), "names.dat".into()));
        assert_eq!(list.still(&Needle::new("nowhere")).unwrap(), Still::Nowhere);
        // The check judges each state by itself: both files are normal text in the newest one, and at the beginning, too.
        let c = list.check("Shenzhen", How::Exact, Some("HEAD~9"), None, &p).unwrap();
        assert_eq!((c.now, c.allowed, c.files.len(), c.uncounted), (5, 4, 1, Still::Nowhere));
        assert_eq!(list.now_alone(&Needle::new("Shenzhen"), 1).unwrap(), 5);
        assert_eq!(
            list.left().iter().map(|x| (x.path.as_str(), x.now())).collect::<Vec<_>>(),
            [("names.dat", 1), ("pic.txt", 1)]
        );
    }
    // Before the file grew, nobody could know. The shorter history counts it.
    l.git(&["reset", "-q", "--hard", "HEAD~8"]);
    let list = right(&l.0, &wish());
    assert_eq!(list.word("Shenzhen").unwrap(), [(0, 4)]);
}

#[test]
fn grows_with_the_branch_and_survives_a_rebase() {
    let l = Lab::init("grows", &[]);
    let mut dice = Dice(3);
    for round in 0..14 {
        l.live(&mut dice, 3);
        let list = right(&l.0, &wish());
        assert!(list.pieces.len() < 12, "{round}");
        assert!(right(&l.0, &wish()).made.is_none());
    }
    let main = l.git(&["rev-parse", "main"]);
    l.git(&["checkout", "-q", "-b", "other", "main~20"]);
    l.live(&mut dice, 4);
    right(&l.0, &wish());
    l.git(&["checkout", "-q", "main"]);
    assert!(right(&l.0, &wish()).made.is_none(), "the list of the first branch is still there");
    l.git(&["reset", "-q", "--hard", "main~5"]);
    right(&l.0, &wish());
    l.live(&mut dice, 2);
    let a = right(&l.0, &wish());
    // The same answers as a list that is made at once.
    let b = right(&l.0, &Wish { fresh: true, ..wish() });
    let p = Progress::new(1);
    assert_eq!(a.left(), b.left());
    for since in [0, 7, a.steps() as u32 - 2] {
        let words = |l: &grepback_core::list::List| {
            l.new_words(since, &p).unwrap().into_iter().map(|n| (n.word, n.first, n.now)).collect::<Vec<_>>()
        };
        assert_eq!(words(&a), words(&b));
    }
    right(&l.0, &Wish { tip: main, ..wish() });
}

#[test]
fn working_copies_bare_ones_and_borrowed_objects() {
    let l = Lab::init("places", &[]);
    l.live(&mut Dice(5), 12);
    let side = Lab::new("places-side");
    let tree = side.0.join("tree");
    l.git(&["worktree", "add", "-q", "-b", "wt", tree.to_str().unwrap(), "main~2"]);
    std::fs::write(tree.join("new.txt"), "in_the_other_folder\n").unwrap();
    git(&tree, &["add", "-A"]);
    git(&tree, &["commit", "-q", "-m", "elsewhere"]);
    std::fs::create_dir_all(tree.join("src/deep")).unwrap();
    right(&tree.join("src/deep"), &wish());
    right(&l.0, &wish());
    let bare = side.0.join("bare.git");
    let from = l.0.to_str().unwrap();
    git(&side.0, &["clone", "-q", "--bare", from, bare.to_str().unwrap()]);
    right(&bare, &wish());
    // This one has no objects of its own.
    let shared = side.0.join("shared");
    git(&side.0, &["clone", "-q", "--shared", from, shared.to_str().unwrap()]);
    right(&shared, &wish());
}

#[test]
fn cut_histories_say_so() {
    let l = Lab::init("cut", &[]);
    l.live(&mut Dice(9), 14);
    let side = Lab::new("cut-side");
    let url = format!("file://{}", l.0.display());
    let shallow = side.0.join("shallow");
    git(&side.0, &["clone", "-q", "--depth=4", &url, shallow.to_str().unwrap()]);
    assert!(right(&shallow, &wish()).cut());
    // Fetching more, but not everything: the list of the first border is of no use any more.
    git(&shallow, &["fetch", "-q", "--depth=9"]);
    assert!(right(&shallow, &wish()).cut());
    git(&shallow, &["fetch", "-q", "--deepen=2"]);
    assert!(right(&shallow, &wish()).cut());
    // Fetching the rest must not leave the short list in place.
    git(&shallow, &["fetch", "-q", "--unshallow"]);
    assert!(!right(&shallow, &wish()).cut());

    l.git(&["config", "uploadpack.allowFilter", "true"]);
    let partial = side.0.join("partial");
    git(&side.0, &["clone", "-q", "--no-checkout", "--filter=blob:none", &url, partial.to_str().unwrap()]);
    assert!(matches!(list(&partial, &wish()), Err(Error::Partial(_))));
    let without = Wish { skip: Skip::default().also(Reason::Missing), ..wish() };
    let l = list(&partial, &without).unwrap();
    assert!(l.left().iter().any(|x| x.reason == Reason::Missing));
}

#[test]
fn what_is_no_file_and_what_nobody_wrote() {
    let l = Lab::init("skips", &[]);
    l.write("Cargo.lock", b"locked\n");
    l.write("web/node_modules/lib/index.js", b"copied\n");
    l.write("web/app.min.js", b"small\n");
    l.write("picture", b"PNG\0binary\n");
    l.write("long.txt", &[vec![b'x'; 6000], b"\nlonger\n".to_vec()].concat());
    l.write("large.txt", "large_file\n".repeat(200_000).as_bytes());
    l.write("fine.txt", b"fine\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("fine.txt", l.0.join("link")).unwrap();
    l.commit("one");
    // A file becomes a folder, a folder a file; a text becomes binary and comes back.
    std::fs::remove_file(l.0.join("fine.txt")).unwrap();
    l.write("fine.txt/fine.txt", b"fine deeper\n");
    l.write("picture", b"text now\n");
    l.commit("two");
    l.write("picture", b"\0again\n");
    std::fs::remove_dir_all(l.0.join("web")).unwrap();
    l.commit("three");
    l.git(&["repack", "-adfq"]);
    let p = Progress::new(2);
    let list = list(&l.0, &wish()).unwrap();
    let words =
        |k| list.counts(k, &p).unwrap().into_iter().map(|(w, n)| format!("{w}{n}")).collect::<Vec<_>>().join(" ");
    assert_eq!(words(0), "fine1");
    // Left out once, left out for the whole stay.
    assert_eq!(words(1), "deeper1 fine1");
    assert_eq!(words(2), "deeper1 fine1");
    let left = list.left();
    let at = |path: &str| left.iter().find(|l| l.path == path).map(|l| (l.reason, l.now()));
    assert_eq!(at("Cargo.lock"), Some((Reason::Lock, 1)));
    assert_eq!(at("web/node_modules/"), Some((Reason::Copies, 0)));
    assert_eq!(at("web/app.min.js"), Some((Reason::Minified, 0)));
    assert_eq!(at("long.txt"), Some((Reason::Minified, 1)));
    assert_eq!(at("large.txt"), Some((Reason::Large, 1)));
    assert_eq!(at("picture"), Some((Reason::Binary, 1)));
    right(&l.0, &Wish { skip: Skip(0), ..wish() });
}

#[test]
fn paths_and_texts_and_reasons() {
    let l = Lab::init("asks", &[]);
    l.write("src/a.py", b"import old\n\ndef go():\n    raise ValueError('x')\n    old()\n");
    l.write("doc/a.md", b"old docs\n");
    l.commit("start");
    l.git(&["checkout", "-q", "-b", "clean"]);
    l.write("src/a.py", b"import new\n\ndef go():\n    raise ValueError('x')\n    new()\n");
    l.commit("Take old out\n\nIt was slow. token = 'q7ZpL2mX9vRt4KsW8nYb'");
    l.git(&["checkout", "-q", "main"]);
    l.write("x", b"x\n");
    l.commit("meanwhile");
    l.git(&["merge", "-q", "--no-ff", "-m", "Merge clean", "clean"]);
    let p = Progress::new(2);
    let only = Wish { only: vec!["src".into()], ..wish() };
    let src = list(&l.0, &only).unwrap();
    let life = Life::of(&src.find("old", How::Exact, &p).unwrap().hits);
    assert_eq!((life.first, life.left(), life.peak.1), (Some(0), Some(2), 2));
    let why = src.why(2, &Needle::new("old"), Kind::Left).unwrap();
    assert_eq!(why.message, "Merge clean");
    assert_eq!(why.inside.unwrap().2, "Take old out");
    assert_eq!(why.files[0].path, "src/a.py");
    let shown: Vec<_> =
        why.files[0].places.concat().into_iter().filter(|s| s.hit).map(|s| (s.number, s.text)).collect();
    assert_eq!(shown, [(1, "import old".to_string()), (5, "    old()".to_string())]);

    let all = list(&l.0, &wish()).unwrap();
    assert_eq!(all.find("old", How::Exact, &p).unwrap().hits, [(0, 3), (2, -2)]);
    assert_eq!(all.find("raise ValueError(", How::Exact, &p).unwrap().hits, [(0, 1)]);
    assert_eq!(all.find("valueerror", How::AnyCase, &p).unwrap().hits, [(0, 1)]);
    assert_eq!(all.find("value", How::Part, &p).unwrap().hits, [(0, 1)]);
    assert_eq!(all.find("Value", How::Start, &p).unwrap().hits, [(0, 1)]);
    let c = all.check("old", How::Exact, Some("main~1"), None, &p).unwrap();
    assert_eq!((c.now, c.allowed, c.ok()), (1, 3, true));
    let c = all.check("new", How::Exact, Some("main~1"), None, &p).unwrap();
    assert_eq!((c.now, c.allowed, c.ok(), c.files[0].path.as_str()), (2, 0, false, "src/a.py"));
    // The branch left the main line after step 0, so everything from step 1 on is new to it.
    assert_eq!(all.since("clean", &all.dates()).unwrap(), 1);
    assert_eq!(all.since("main~1", &all.dates()).unwrap(), 2);
    assert_eq!(all.new_words(1, &p).unwrap().into_iter().map(|n| n.word).collect::<Vec<_>>(), ["new"]);
}

#[test]
fn nothing_there() {
    let l = Lab::init("empty", &[]);
    assert!(list(&l.0, &wish()).is_err());
    l.git(&["commit", "-q", "--allow-empty", "-m", "nothing"]);
    let x = right(&l.0, &wish());
    assert_eq!(x.find("word", How::Exact, &Progress::new(1)).unwrap().hits, []);
}

#[test]
fn commits_of_all_branches() {
    let l = Lab::init("branches", &[]);
    l.live(&mut Dice(21), 30);
    let skip = Skip::default();
    let list = list(&l.0, &wish()).unwrap();
    for word in ["newName", "useState", "كلمة"] {
        let mut theirs = std::collections::BTreeMap::new();
        for line in l.git(&["rev-list", "--no-merges", "--parents", "main"]).lines() {
            let mut ids = line.split(' ');
            let after = slowly(&l.0, ids.next().unwrap(), skip, &Default::default());
            let before = ids.next().map_or(Counts::new(), |p| slowly(&l.0, p, skip, &Default::default()));
            let n = after.get(word).unwrap_or(&0) - before.get(word).unwrap_or(&0);
            if n != 0 {
                theirs.insert(line.split(' ').next().unwrap().to_string(), n);
            }
        }
        let ours: std::collections::BTreeMap<String, i64> = list
            .commits(&Needle::new(word), &Progress::new(3))
            .unwrap()
            .into_iter()
            .map(|(s, n)| (s.id.hex(list.repo.kind), n))
            .collect();
        assert_eq!(ours, theirs, "{word}");
        // One word looked up in the list and counted as a piece of text give the same.
        let needle = Needle::new(word);
        for k in [3, list.steps() as u32 - 1] {
            let tree = Repo::resolve(&list.repo, &list.id(k as usize).hex(list.repo.kind)).unwrap();
            let tree = list.repo.reader(1 << 20).unwrap().commit(&tree).unwrap().tree;
            assert!(list.out_at(k).is_empty());
            let n = list.count_in(tree, &needle, &Progress::new(1)).unwrap();
            assert_eq!(n, grepback_core::ask::at(&list.word(word).unwrap(), k));
        }
    }
}
use grepback_git::refs::Repo;
