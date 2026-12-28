//! Answers that are easy to get wrong without anybody noticing: "never", "gone", "ok", a date, a sum.

mod common;
use common::*;
use grepback_core::answer::status;
use grepback_core::ask::{self, How, Kind, Life};
use grepback_core::list::{List, Wish};
use grepback_core::story::{Elsewhere, Still};
use grepback_core::version::{best, Version};
use grepback_core::words::Needle;
use grepback_core::Progress;

const LONG: usize = 900;

fn open(l: &Lab) -> List {
    list(&l.0, &Wish::default()).unwrap()
}
fn told(l: &List, word: &str) -> (&'static str, Elsewhere) {
    let n = Needle::new(word);
    let life = Life::of(&l.word(word).unwrap());
    let e = l.elsewhere(&n, &Progress::new(2)).unwrap();
    (status(l, &life, Some(&e)), e)
}

#[test]
fn never_is_said_only_when_it_is_true() {
    let l = Lab::init("never", &[]);
    l.write("a.js", b"TOKENX a\n");
    l.write("vendor/x.c", b"libfoo call\n");
    l.write("k", b"k\n");
    l.commit("one");
    l.write("a.js", "TOKENX;".repeat(LONG).as_bytes());
    l.commit("two");
    std::fs::remove_file(l.0.join("a.js")).unwrap();
    std::fs::remove_dir_all(l.0.join("vendor")).unwrap();
    l.commit("three");
    // Tried on a branch and thrown away there.
    l.git(&["checkout", "-q", "-b", "side"]);
    l.write("b", b"bar here\n");
    l.commit("add bar");
    std::fs::remove_file(l.0.join("b")).unwrap();
    l.write("q", b"q\n");
    l.commit("bar was too slow");
    l.git(&["checkout", "-q", "main"]);
    l.git(&["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    let all = open(&l);
    let (s, e) = told(&all, "TOKENX");
    let o = e.outside.unwrap();
    assert_eq!((s, o.first, o.left, o.now, o.path.as_str()), ("only_in_uncounted", 0, Some(2), 0, "a.js"));
    let (s, e) = told(&all, "libfoo");
    assert_eq!((s, e.outside.unwrap().path.as_str()), ("only_in_uncounted", "vendor/x.c"));
    let (s, e) = told(&all, "bar");
    let b = e.branch.unwrap();
    assert_eq!(
        (s, b.came.title.as_str(), b.left.unwrap().title.as_str()),
        ("only_on_branches", "add bar", "bar was too slow")
    );
    let (s, e) = told(&all, "zebra");
    assert!(s == "never" && e.all());
    assert_eq!(told(&all, "k").0, "there");
}

#[test]
fn the_check_judges_each_state_by_itself() {
    let l = Lab::init("guard", &[]);
    l.write("vendor/x.c", b"oldApi()\n");
    l.write("gen.js", "oldApi;".repeat(LONG).as_bytes());
    l.write("a", b"x oldApi OldApi my_oldApi\n");
    l.commit("one");
    l.git(&["checkout", "-q", "-b", "feat"]);
    l.write("a", "oldApi;".repeat(LONG).as_bytes());
    l.commit("a long line in between");
    l.write("a", "oldApi;\n".repeat(9).as_bytes());
    l.commit("and away again");
    let p = Progress::new(2);
    let all = open(&l);
    // The picture leaves the file out for its whole stay. The check must not.
    assert_eq!(all.word("oldApi").unwrap(), []);
    let c = all.check("oldApi", How::Exact, Some("main"), None, &p).unwrap();
    assert_eq!((c.now, c.allowed, c.ok(), c.files.len()), (9, 1, false, 1));
    assert_eq!(c.uncounted, Still::There(Some(1 + LONG as i64), "gen.js".into()));
    let c = all.check("oldApi", How::Exact, None, Some(0), &p).unwrap();
    assert!(!c.ok());
    // The number for the next command is the one that the check finds.
    assert_eq!(all.now_alone(&Needle::new("oldApi"), 0).unwrap(), 9);
    // The same way to compare as in the picture.
    l.git(&["checkout", "-q", "main"]);
    let all = open(&l);
    for (word, how, n) in [
        ("oldapi", How::AnyCase, 2),
        ("api", How::Part, 3),
        ("old", How::Start, 1),
        ("oldApi", How::Exact, 1),
        ("oldapi", How::Exact, 0),
    ] {
        let c = all.check(word, how, None, Some(0), &p).unwrap();
        let picture: i64 = all.find(word, how, &p).unwrap().hits.iter().map(|h| h.1).sum();
        assert_eq!((c.now, picture, c.ok()), (n, n, n == 0), "{word} {how:?}");
        let commits: i64 = all.commits(&Needle::like(word, how), &p).unwrap().iter().map(|h| h.1).sum();
        assert_eq!(commits, n, "{word} {how:?}");
    }
}

/// One text in 2,100 files: more than 2^31 words.
#[test]
fn large_sums() {
    let l = Lab::init("sums", &[]);
    l.write("a", "a\n".repeat(1 << 20).as_bytes());
    let blob = l.git(&["hash-object", "-w", "a"]);
    let tree: String = (0..2100).map(|n| format!("100644 blob {blob}\tf{n:04}\n")).collect();
    std::fs::write(l.0.join("tree"), tree).unwrap();
    let tree = std::process::Command::new("git")
        .current_dir(&l.0)
        .arg("mktree")
        .stdin(std::fs::File::open(l.0.join("tree")).unwrap())
        .output()
        .unwrap();
    let tree = String::from_utf8(tree.stdout).unwrap();
    let id = l.git(&["commit-tree", tree.trim(), "-m", "many"]);
    l.git(&["update-ref", "refs/heads/main", &id]);
    let (all, p) = (open(&l), Progress::new(4));
    let truth = 2100 * (1i64 << 20);
    assert_eq!(all.word("a").unwrap(), [(0, truth)]);
    assert_eq!(all.find("a\na", How::Exact, &p).unwrap().hits, [(0, truth - 2100)]);
    let c = all.check("a", How::Exact, None, Some(5), &p).unwrap();
    assert!(c.now == truth && !c.ok());
}

/// When the files that are not counted are too many to look into, nobody says "gone" without a hint, and no number.
#[test]
fn too_much_to_look_into() {
    let l = Lab::init("toomuch", &[]);
    l.write("main.c", b"oldThing()\n");
    l.write("vendor/zz.c", b"oldThing()\n");
    let filler = "filler line of text\n".repeat(104_000);
    l.write("vendor/f100.c", filler.as_bytes());
    for n in 101..700 {
        std::fs::hard_link(l.0.join("vendor/f100.c"), l.0.join(format!("vendor/f{n}.c"))).unwrap();
    }
    l.commit("one");
    l.write("main.c", b"none\n");
    l.commit("two");
    let all = open(&l);
    assert_eq!(Life::of(&all.word("oldThing").unwrap()).now, 0);
    assert_eq!(all.still(&Needle::new("oldThing")).unwrap(), Still::Unknown);
    assert_eq!(all.still(&Needle::new("filler")).unwrap(), Still::There(None, "vendor/f100.c".into()));
}

/// Two names that are no text and differ in one byte are two files.
#[test]
fn names_that_are_no_text() {
    let l = Lab::init("names", &[]);
    l.write("one", b"text one\n");
    l.write("two", b"bin\0two\n");
    let (one, two) = (l.git(&["hash-object", "-w", "one"]), l.git(&["hash-object", "-w", "two"]));
    let tree = |files: &[(&str, &[u8])]| {
        let mut t = vec![];
        for (id, name) in files {
            t.extend(format!("100644 blob {id}\t").as_bytes());
            t.extend(*name);
            t.push(0);
        }
        std::fs::write(l.0.join("tree"), t).unwrap();
        let o = std::process::Command::new("git")
            .current_dir(&l.0)
            .args(["mktree", "-z"])
            .stdin(std::fs::File::open(l.0.join("tree")).unwrap())
            .output()
            .unwrap();
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    };
    let a = l.git(&["commit-tree", &tree(&[(&one, b"x\xFF")]), "-m", "1"]);
    let b = l.git(&["commit-tree", &tree(&[(&two, b"x\xFE"), (&one, b"x\xFF")]), "-p", &a, "-m", "2"]);
    let c = l.git(&["commit-tree", &tree(&[(&one, b"x\xFF")]), "-p", &b, "-m", "3"]);
    l.git(&["update-ref", "refs/heads/main", &c]);
    let all = right(&l.0, &Wish::default());
    assert_eq!(all.word("one").unwrap(), [(0, 1)]);
    assert_eq!(all.left().iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), ["x\\xFE"]);
    let only = list(&l.0, &Wish { only: vec!["x\\xFF".into()], ..Wish::default() }).unwrap();
    assert!(only.word("one").unwrap() == [(0, 1)] && only.left().is_empty());
}

#[test]
fn a_move_is_no_loss() {
    let l = Lab::init("moves", &[]);
    l.write("a.py", b"widget 1\nwidget 2\nwidget 3\n");
    l.commit("one");
    l.git(&["mv", "a.py", "b.py"]);
    l.commit("rename");
    let w = open(&l).why(1, &Needle::new("widget"), Kind::Moved).unwrap();
    let mut files: Vec<_> = w.files.iter().map(|f| (f.path.as_str(), f.before, f.after)).collect();
    files.sort();
    assert_eq!(files, [("a.py", 3, 0), ("b.py", 0, 3)]);
}

/// A list of another project, put in place with right checksums.
#[test]
fn a_foreign_list_is_noticed() {
    let (good, bad) = (Lab::init("honest", &[]), Lab::init("liar", &[]));
    for k in 0..4 {
        good.write("a", format!("truth {k}\n").as_bytes());
        good.commit("x");
        bad.write("a", "lie ".repeat(k + 1).as_bytes());
        bad.commit("y");
    }
    open(&good);
    open(&bad);
    let of = |l: &Lab| l.0.join(".git/grepback");
    std::fs::remove_dir_all(of(&good)).unwrap();
    std::fs::rename(of(&bad), of(&good)).unwrap();
    let text = std::fs::read_to_string(of(&good).join("branches")).unwrap();
    let line: Vec<&str> = text.lines().nth(1).unwrap().split(' ').collect();
    let tip = good.git(&["rev-parse", "HEAD"]);
    let new = [&[line[0], &tip], &line[2..line.len() - 1]].concat().join(" ");
    let sum = grepback_git::check::crc32(new.as_bytes());
    std::fs::write(of(&good).join("branches"), format!("branches 1\n{new} {sum:x}\n")).unwrap();
    let all = right(&good.0, &Wish::default());
    assert!(all.made.is_some() && all.word("lie").unwrap().is_empty());
}

/// A clock that runs ahead must not stretch the picture, and a date is never in the past.
#[test]
fn days_that_have_not_come_yet() {
    let l = Lab::init("clocks", &[]);
    for (k, day) in ["2018-01-01T10:00:00Z", "2020-01-01T10:00:00Z", "2099-01-01T10:00:00Z"].into_iter().enumerate() {
        l.write("a", "old\n".repeat(9 - k).as_bytes());
        l.git(&["add", "-A"]);
        let o = std::process::Command::new("git")
            .current_dir(&l.0)
            .args(["-c", "user.name=S", "-c", "user.email=s@example.com", "commit", "-q", "-m", day])
            .env("GIT_COMMITTER_DATE", day)
            .output()
            .unwrap();
        assert!(o.status.success());
    }
    let all = open(&l);
    let now = grepback_core::day::now();
    let dates = all.dates();
    assert!(dates[2] <= now + 5 && dates[2] > dates[1] && all.from_the_future() == 1);
    assert!(all.since("7d", &dates).unwrap() == 2);
    assert!(matches!(ask::pace(&dates, &all.word("old").unwrap(), now), ask::Pace::No(_)));
}

#[test]
fn the_same_letters_in_other_signs() {
    let l = Lab::init("marks", &[]);
    l.write("a", "cafe\u{301} r\u{e9}sum\u{e9} cafeteria".as_bytes());
    l.commit("one");
    let (all, p) = (open(&l), Progress::new(1));
    assert_eq!(all.near("caf\u{e9}", 5, &p).unwrap(), ["cafe\u{301}"]);
    assert_eq!(all.near("re\u{301}sume\u{301}", 5, &p).unwrap(), ["r\u{e9}sum\u{e9}"]);
}

/// Three places on side branches where a word can hide from a search that only follows what single changes brought.
#[test]
fn never_looks_into_every_corner_of_a_branch() {
    let l = Lab::init("corners", &[]);
    l.write("k", b"k\n");
    l.commit("one");
    let back = |title: &str| {
        l.git(&["checkout", "-q", "main"]);
        l.git(&["merge", "-q", "--no-ff", "-m", title, "side"]);
        l.git(&["branch", "-q", "-D", "side"]);
    };
    // In a folder that is not counted, and it never reached the main line.
    l.git(&["checkout", "-q", "-b", "side"]);
    l.write("vendor/lib.c", b"copiedOnly()\n");
    l.commit("bring a library");
    l.git(&["rm", "-q", "-r", "vendor"]);
    l.write("n", b"n\n");
    l.commit("without the library");
    back("Merge one");
    // Written into a merge inside of the branch, by hand. No other change ever brought it.
    for (n, word) in ["mergedOnly", "mergedTwice"].into_iter().enumerate() {
        l.git(&["checkout", "-q", "-b", "side"]);
        l.git(&["checkout", "-q", "-b", "inner"]);
        l.write(&format!("inner{n}"), b"i\n");
        l.commit("inner");
        l.git(&["checkout", "-q", "side"]);
        l.write(&format!("outer{n}"), b"o\n");
        l.commit("outer");
        l.git(&["merge", "-q", "--no-ff", "--no-commit", "inner"]);
        l.write("hand", format!("{word}\n").as_bytes());
        l.commit("Merge inner, with a hand");
        l.git(&["branch", "-q", "-D", "inner"]);
        if n == 0 {
            l.git(&["rm", "-q", "hand"]);
            l.commit("away with the hand");
            back("Merge two");
        } else {
            // It goes with the merge into the main line.
            l.git(&["checkout", "-q", "main"]);
            l.git(&["merge", "-q", "--no-ff", "--no-commit", "side"]);
            l.git(&["rm", "-q", "-f", "hand"]);
            l.commit("Merge three, without the hand");
        }
    }
    let all = open(&l);
    for (word, came, left) in [
        ("copiedOnly", "bring a library", Some("without the library")),
        ("mergedOnly", "Merge inner, with a hand", Some("away with the hand")),
        ("mergedTwice", "Merge inner, with a hand", None),
    ] {
        let (s, e) = told(&all, word);
        assert_eq!(s, "only_on_branches", "{word}");
        let b = e.branch.unwrap();
        assert_eq!((b.came.title.as_str(), b.left.as_ref().map(|s| s.title.as_str())), (came, left), "{word}");
    }
    assert_eq!(told(&all, "zebra").0, "never");
}

/// A branch or a version that was never merged is a part of the project, too: "never" would be wrong.
#[test]
fn never_looks_at_branches_that_were_not_merged() {
    let l = Lab::init("open", &[]);
    l.write("a", b"base\n");
    l.commit("Base");
    l.git(&["checkout", "-q", "-b", "try/cache"]);
    l.write("b", b"standsThere wentThere\n");
    l.write("vendor/x.c", b"copiedThere\n");
    l.commit("Try it");
    l.write("b", b"standsThere\n");
    l.commit("Without one of them");
    l.git(&["tag", "-a", "-m", "x", "v0.1-try"]);
    l.git(&["checkout", "-q", "main"]);
    l.write("a", b"base second\n");
    l.commit("Go on");
    // A tag can name a file, too, and git keeps notes and other things of its own beside the branches.
    let file = l.git(&["rev-parse", "HEAD:a"]);
    l.git(&["tag", "a-file", file.trim()]);
    let all = open(&l);
    for (word, left, now) in
        [("standsThere", None, 1), ("wentThere", Some("Without one of them"), 0), ("copiedThere", None, 0)]
    {
        let (s, e) = told(&all, word);
        assert_eq!(s, "only_on_branches", "{word}");
        let b = e.branch.unwrap();
        assert_eq!((b.came.title.as_str(), b.left.as_ref().map(|s| s.title.as_str())), ("Try it", left), "{word}");
        let o = b.open.unwrap();
        assert_eq!((o.name.as_str(), o.now), ("try/cache", now), "{word}");
    }
    let (s, e) = told(&all, "zebra");
    assert!(s == "never" && e.open_branches);
    // Only the tag is left, and later the word is on the main line behind an older version.
    l.git(&["branch", "-q", "-D", "try/cache"]);
    assert_eq!(told(&open(&l), "standsThere").1.branch.unwrap().open.unwrap().name, "v0.1-try");
    let old = list(&l.0, &Wish { tip: "main~1".into(), ..Default::default() }).unwrap();
    assert_eq!(told(&old, "second").1.branch.unwrap().open.unwrap().name, "main");
    // A branch whose commit is lost: nobody may say "never" any more.
    l.write(".git/refs/heads/lost", b"1234567890123456789012345678901234567890\n");
    assert_eq!(told(&open(&l), "zebra").0, "not_found");
}

/// The words that came in the change in which another one went, also when they have gone since.
#[test]
fn what_took_its_place() {
    let l = Lab::init("place", &[]);
    for (n, name) in ["getUser", "fetchUser", "loadUser"].into_iter().enumerate() {
        l.write("a", format!("{name}()\n").repeat(9).as_bytes());
        l.commit(&format!("step {n}"));
        // Each change alone, so that the list has several pieces.
        open(&l);
    }
    let p = Progress::new(2);
    for all in [open(&l), list(&l.0, &Wish { fresh: true, ..Wish::default() }).unwrap()] {
        assert_eq!(all.successors("getUser", 1, 9, &p).unwrap(), [("fetchUser".to_string(), 9)]);
        assert_eq!(all.successors("fetchUser", 2, 9, &p).unwrap(), [("loadUser".to_string(), 9)]);
    }
}

/// Tags on the main line, on a branch, on a branch of that branch, on a line of its own, on a file: git is the judge.
#[test]
fn where_each_version_stands() {
    let lab = Lab::init("versions", &[]);
    let save = |n: usize| {
        lab.write("a", format!("word{n}\n").as_bytes());
        lab.commit(&format!("change {n}"));
    };
    (0..2).for_each(save);
    lab.git(&["tag", "1.0"]);
    (2..4).for_each(save);
    lab.git(&["checkout", "-q", "-b", "stable"]);
    for (n, tag) in ["2.0rc1", "2.0", "2.0.1", "2.0.2"].iter().enumerate() {
        save(10 + n);
        lab.git(&["tag", "-a", "-m", "a tag with a text", tag]);
        if *tag == "2.0" {
            lab.git(&["checkout", "-q", "-b", "long"]);
            save(20);
            lab.git(&["tag", "2.0-long"]);
            lab.git(&["checkout", "-q", "stable"]);
        }
    }
    lab.git(&["checkout", "-q", "--orphan", "alone"]);
    save(30);
    lab.git(&["tag", "0.1-alone"]);
    lab.git(&["checkout", "-q", "main"]);
    let blob = lab.git(&["rev-parse", "HEAD:a"]);
    lab.git(&["tag", "a-file", blob.trim()]);
    (4..9).for_each(save);
    lab.git(&["tag", "3.0"]);

    let line: Vec<String> =
        lab.git(&["rev-list", "--first-parent", "--reverse", "main"]).lines().map(String::from).collect();
    let mut want = vec![];
    for tag in lab.git(&["tag"]).lines() {
        if lab.git(&["cat-file", "-t", &format!("{tag}^{{}}")]).trim() != "commit" {
            continue;
        }
        let way = lab.git(&["rev-list", "--first-parent", tag]);
        if let Some((back, id)) = way.lines().enumerate().find(|(_, id)| line.iter().any(|x| x == id)) {
            let step = line.iter().position(|x| x == id).unwrap() as u32;
            want.push(Version { step, beside: back > 0, name: tag.into() });
        }
    }
    want.sort();
    assert_eq!(want.len(), 7);
    assert_eq!(open(&lab).tags().unwrap(), want);
    let names: Vec<_> = best(&want).into_iter().map(|v| (v.name, v.beside)).collect();
    assert_eq!(names, [("1.0".into(), false), ("2.0".into(), true), ("3.0".into(), false)]);
}
