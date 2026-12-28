//! What somebody chooses: paths that are left out, a page without lines and messages, a page in parts.

mod common;
use common::*;
use grepback_core::answer::{left_out, status};
use grepback_core::ask::{How, Life};
use grepback_core::list::Wish;
use grepback_core::pack::Take;
use grepback_core::page::{make, make_parts, Options};
use grepback_core::skip::Reason;
use grepback_core::story::Still;
use grepback_core::words::Needle;
use grepback_core::Progress;
use grepback_git::hash::sha256;
use grepback_git::inflate::Inflater;
use grepback_git::{Oid, OidKind};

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

/// One block, unpacked. Behind its end stand zeros.
fn open(block: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    Inflater::default().peek(&[&[0x78, 0x9C][..], block].concat(), &mut out, 1 << 20);
    out
}
/// A page file, opened: the head, and all blocks unpacked, one behind the other.
fn read(page: &[u8]) -> (String, Vec<u8>) {
    let n = u32::from_le_bytes(page[16..20].try_into().unwrap()) as usize;
    let head = String::from_utf8(page[20..20 + n].to_vec()).unwrap();
    let mut blocks = vec![];
    for part in ["\"word_blocks\":", "\"step_blocks\":", "\"last_block\":"] {
        // Each place ends with two numbers and a bracket: where the block lies, and how long it is.
        for place in head.split(part).nth(1).unwrap().split("\":").next().unwrap().split(']') {
            let mut numbers = place.rsplit(',').map_while(|x| x.trim_start_matches('[').parse::<usize>().ok());
            if let (Some(len), Some(at)) = (numbers.next(), numbers.next()) {
                blocks.extend(open(&page[20 + n + at..20 + n + at + len]));
            }
        }
    }
    (head, blocks)
}
fn holds(b: &[u8], text: &str) -> bool {
    b.windows(text.len()).any(|w| w == text.as_bytes())
}

#[test]
fn a_public_page_shows_no_lines_and_no_messages() {
    let l = Lab::init("public", &[]);
    for (k, (name, title)) in
        [("oldName", "Bring it"), ("newName", "Omar wanted this"), ("newName", "Later")].iter().enumerate()
    {
        for f in ["a", "b", "c"] {
            l.write(&format!("{f}.py"), format!("def run():\n    {name}() # my_line {k}\n").repeat(4).as_bytes());
        }
        l.commit(title);
    }
    l.git(&["tag", "v1", "main~2"]);
    let all = list(&l.0, &Wish::default()).unwrap();
    let mut o = Options { name: "x".into(), most: 1 << 24, licence: Some("MIT".into()), ..Options::default() };
    let p = Progress::new(2);
    let (head, blocks) = read(&make(&all, &o, &p).unwrap());
    assert!(head.contains("\"public\":false") && holds(&blocks, "wanted this") && holds(&blocks, "my_line 0"));
    o.public = true;
    let (head, blocks) = read(&make(&all, &o, &p).unwrap());
    assert!(head.contains("\"public\":true") && head.contains("\"licence\":\"MIT\""), "{head}");
    // The words are there, with their numbers, and nothing else.
    assert!(holds(&blocks, "oldname\0oldName") && holds(&blocks, "\"last\":{}"));
    for text in ["wanted", "Bring", "Later", "def run", "my_line 0", "    "] {
        assert!(!holds(&blocks, text) && !head.contains(text), "{text}");
    }
    for (name, data) in make_parts(&all, &o, &p).unwrap() {
        if name == "head.json" {
            assert!(holds(&data, "\"public\":true") && holds(&data, "\"parts\":true"));
        }
        if name.starts_with("s-") {
            let out = open(&data);
            let mut t = Take::new(&out);
            for _ in 0..all.steps() {
                // The name, the time, merge or not, the title.
                let (_, _, _, title) = (t.bytes(5), t.signed(), t.bytes(1), t.text());
                assert!(title.is_empty());
            }
        }
        assert!(!name.starts_with("l-") || !holds(&open(&data), "my_line"));
    }
}

/// Every name fits to its content, no file is too large, and the same history gives the same files.
#[test]
fn a_page_in_parts() {
    let l = Lab::init("parts", &[]);
    // Words that cannot be squeezed well, so that there are several files.
    let mut dice = Dice(77);
    let mut text = String::new();
    for _ in 0..40_000 {
        let name: String = (0..12).map(|_| (b'a' + dice.to(26) as u8) as char).collect();
        text += &format!("{name} = 1\n");
    }
    l.write("src/names.py", text.as_bytes());
    l.commit("many names");
    l.git(&["tag", "v1"]);
    l.write("src/names.py", &text.as_bytes()[..400_000]);
    l.commit("fewer names");
    let all = list(&l.0, &Wish::default()).unwrap();
    let o = Options { name: "x".into(), most: 1 << 24, ..Options::default() };
    let files = make_parts(&all, &o, &Progress::new(3)).unwrap();
    assert_eq!(files, make_parts(&all, &o, &Progress::new(1)).unwrap());
    // The block of a start word is a file by itself, so the first picture does not wait for its neighbours.
    let head_of = |files: &[(String, Vec<u8>)]| {
        String::from_utf8(files.iter().find(|f| f.0 == "head.json").unwrap().1.clone()).unwrap()
    };
    let alone = |files: &[(String, Vec<u8>)], word: &str| {
        let head = head_of(files);
        let mut one = files.iter().filter(|f| f.0.starts_with("w-") && head.contains(&format!(",0,{}]", f.1.len())));
        one.any(|f| holds(&open(&f.1), &format!("\0{word}")))
    };
    let word = text[360_000..].lines().nth(1).unwrap()[..12].to_string();
    let two = Options { start: vec!["1".into(), word.clone()], ..o.clone() };
    let two = make_parts(&all, &two, &Progress::new(3)).unwrap();
    assert!(alone(&two, "1") && alone(&two, &word) && !alone(&files, &word));
    let blocks = |files: &[(String, Vec<u8>)]| files.iter().filter(|f| f.0.starts_with("w-")).count();
    assert!(blocks(&two) > blocks(&files));
    let head = String::from_utf8(files.iter().find(|f| f.0 == "head.json").unwrap().1.clone()).unwrap();
    let words = files.iter().filter(|f| f.0.starts_with("w-")).count();
    assert!(words > 1, "{words}");
    for (name, data) in files.iter().filter(|f| f.0 != "head.json") {
        assert!(data.len() <= if name.starts_with('s') { 1 << 20 } else { 128 << 10 }, "{name}");
        let sum = Oid::new(&sha256(data)).hex(OidKind::Sha256);
        assert_eq!(name[2..], format!("{}.bin", &sum[..16]));
        assert!(head.contains(&name[..18]));
    }
}

/// Rare words are left out when somebody wants it or when there is no room, and the head says from which number on.
#[test]
fn rare_words_can_stay_out() {
    let l = Lab::init("rare", &[]);
    let line = |n: usize| (1..=n).map(|k| format!("word_{k:03} ").repeat(k) + "\n").collect::<String>();
    l.write("a.txt", line(60).as_bytes());
    l.commit("sixty words, the first one once, the last one sixty times");
    let all = list(&l.0, &Wish::default()).unwrap();
    let page = |most, least| {
        let o = Options { name: "x".into(), most, least, ..Options::default() };
        read(&make(&all, &o, &Progress::new(2)).unwrap())
    };
    let (head, blocks) = page(1 << 24, 0);
    assert!(head.contains("\"min_peak\":1,") && head.contains("\"words\":60,") && holds(&blocks, "word_001\0word_001"));
    let (head, blocks) = page(1 << 24, 7);
    assert!(head.contains("\"min_peak\":7,") && head.contains("\"words\":54,"), "{head}");
    assert!(holds(&blocks, "word_007\0word_007") && !holds(&blocks, "word_006"));
    // Too small for all of them: the commonest stay, and the size is kept.
    let (head, blocks) = page(300, 0);
    let least: usize = head.split("\"min_peak\":").nth(1).unwrap().split(',').next().unwrap().parse().unwrap();
    assert!(least > 1 && head.contains(&format!("\"words\":{},", 61 - least)), "{head}");
    assert!(!holds(&blocks, "word_001") && holds(&blocks, "word_060"));
    // No room at all is no reason to run for ever.
    assert!(page(0, 0).0.contains("\"words\":"));
}

/// A handle from a mail address is answered when somebody types it, but nothing brings it up. An address can begin in the
/// middle of a word: then the piece is no word of its own.
#[test]
fn handles_are_not_proposed() {
    let l = Lab::init("handles", &[]);
    l.write("a.py", "def useful():\n    pass\n# by sexample@site.example, usefully\n".as_bytes());
    l.commit("one");
    l.write("b.py", "# \u{e9}omuster@site.example\ndef useful():\n    pass\n".as_bytes());
    l.commit("two");
    l.git(&["tag", "v1"]);
    l.write("a.py", "def useful():\n    pass\n".as_bytes());
    l.write("b.py", "def useful():\n    pass\n".as_bytes());
    l.commit("three");
    let all = list(&l.0, &Wish::default()).unwrap();
    let o = Options { name: "x".into(), most: 1 << 24, public: true, ..Options::default() };
    let files = make_parts(&all, &o, &Progress::new(2)).unwrap();
    let head = String::from_utf8(files.iter().find(|f| f.0 == "head.json").unwrap().1.clone()).unwrap();
    let since = &head[head.find("\"since\"").unwrap()..];
    assert!(since.contains("usefully") && !since.contains("sexample"), "{since}");
    assert!(files.iter().any(|f| f.0.starts_with("w-") && holds(&open(&f.1), "sexample")));
}
