//! What somebody chooses: paths that are left out, a page without lines and messages, a page in parts.

mod common;
use common::*;
use grepback_core::answer::{left_out, status};
use grepback_core::ask::{How, Life};
use grepback_core::list::Wish;
use grepback_core::skip::Reason;
use grepback_core::story::Still;
use grepback_core::words::Needle;
use grepback_core::Progress;

fn not(paths: &[&str]) -> Wish {
    Wish { not: paths.iter().map(|p| p.to_string()).collect(), ..Wish::default() }
}

#[test]
fn paths_that_are_left_out_on_purpose() {
    let l = Lab::init("not", &[]);
    l.write("src/a.py", b"oldName one\n");
    l.write("src/tests/t.py", b"oldName onlyTest\n");
    l.write("tests/t.py", b"oldName onlyTest\n");
    l.write("tests2/t.py", b"besides\n");
    l.write("vendor/deep/x.c", b"libfoo\n");
    l.write("notes.txt", b"oldName note\n");
    l.commit("one");
    let wish = not(&["tests", "src/tests/", "notes.txt", "vendor/deep", "nowhere"]);
    let p = Progress::new(2);
    right(&l.0, &wish);
    // Another list than the one that counts everything, and each stays where it is.
    assert_eq!(right(&l.0, &Wish::default()).word("oldName").unwrap(), [(0, 4)]);
    assert!(right(&l.0, &wish).made.is_none() && right(&l.0, &Wish::default()).made.is_none());
    // The list grows with the branch.
    l.write("tests/deep/u.py", b"laterTest\n");
    l.write("src/a.py", b"one two\n");
    l.commit("two");
    std::fs::remove_file(l.0.join("notes.txt")).unwrap();
    l.commit("three");
    for fresh in [false, true] {
        let all = right(&l.0, &Wish { fresh, ..wish.clone() });
        assert_eq!(all.word("oldName").unwrap(), [(0, 1), (1, -1)]);
        assert_eq!(all.word("besides").unwrap(), [(0, 1)]);
        assert_eq!(all.find("oldName one", How::Exact, &p).unwrap().hits, [(0, 1), (1, -1)]);
        assert_eq!(all.commits(&Needle::new("oldName"), &p).unwrap().len(), 2);
        let left: Vec<_> = all.left().iter().map(|x| (x.path.clone(), x.reason, x.now())).collect();
        let asked = |path: &str, now| (path.to_string(), Reason::Asked, now);
        // A folder with copies is left out as a whole already, with its own reason.
        let copies = ("vendor/".to_string(), Reason::Copies, 1);
        assert_eq!(left, [copies, asked("notes.txt", 0), asked("src/tests/", 1), asked("tests/", 2)]);
        assert!(left_out(&all).contains("\"path\":\"tests/\",\"reason\":\"asked\""));
        assert_eq!(all.named_nothing(), ["vendor/deep", "nowhere"]);
        // Gone, but not from the files that were left out.
        assert_eq!(all.still(&Needle::new("oldName")).unwrap(), Still::There(Some(2), "src/tests/t.py".into()));
        for (word, says) in [("onlyTest", "only_in_uncounted"), ("libfoo", "only_in_uncounted"), ("zebra", "never")] {
            let e = all.elsewhere(&Needle::new(word), &p).unwrap();
            assert_eq!(status(&all, &Life::default(), Some(&e)), says, "{word}");
        }
        let c = all.check("oldName", How::Exact, Some("main~2"), None, &p).unwrap();
        assert_eq!((c.now, c.allowed, c.uncounted), (0, 1, Still::There(Some(2), "src/tests/t.py".into())));
    }
}
