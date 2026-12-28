//! Packs that no git would write, with all checksums right: circles, lies about sizes, impossible folders.

mod common;
use common::{list, Lab};
use grepback_core::deflate::deflate;
use grepback_core::list::Wish;
use grepback_core::Progress;
use grepback_git::check::{adler32, crc32};
use grepback_git::{Oid, OidKind};

struct Entry {
    name: [u8; 20],
    kind: u8,
    base: Vec<u8>,
    data: Vec<u8>,
    /// What the head says about the size.
    says: u64,
}
fn entry(n: u8, kind: u8, base: &[u8], data: &[u8]) -> Entry {
    Entry { name: [n; 20], kind, base: base.to_vec(), data: data.to_vec(), says: data.len() as u64 }
}
fn zlib(d: &[u8]) -> Vec<u8> {
    [&[0x78, 0x9C][..], &deflate(d), &adler32(d).to_be_bytes()].concat()
}
/// A bare repository with one pack. The entry with the name 1 is the commit.
fn build(lab: &Lab, mut all: Vec<Entry>) {
    lab.write("HEAD", b"ref: refs/heads/main\n");
    lab.write("refs/heads/main", format!("{}\n", "01".repeat(20)).as_bytes());
    let mut pack = [&b"PACK\0\0\0\x02"[..], &(all.len() as u32).to_be_bytes()].concat();
    let mut places = vec![];
    for e in &all {
        let start = pack.len();
        let mut size = e.says >> 4;
        pack.push(e.kind << 4 | (e.says & 15) as u8 | if size > 0 { 128 } else { 0 });
        while size > 0 {
            pack.push((size & 127) as u8 | if size > 127 { 128 } else { 0 });
            size >>= 7;
        }
        pack.extend(&e.base);
        pack.extend(zlib(&e.data));
        places.push((e.name, start as u32, crc32(&pack[start..])));
    }
    pack.extend([0; 20]);
    places.sort();
    all.sort_by_key(|e| e.name);
    let mut idx = b"\xFFtOc\0\0\0\x02".to_vec();
    (0..=255u8).for_each(|b| idx.extend((places.iter().filter(|p| p.0[0] <= b).count() as u32).to_be_bytes()));
    places.iter().for_each(|p| idx.extend(p.0));
    places.iter().for_each(|p| idx.extend(p.2.to_be_bytes()));
    places.iter().for_each(|p| idx.extend(p.1.to_be_bytes()));
    idx.extend([0; 40]);
    lab.write("objects/pack/pack-1.pack", &pack);
    lab.write("objects/pack/pack-1.idx", &idx);
}
fn commit(tree: u8) -> Entry {
    let tree = format!("{tree:02x}").repeat(20);
    entry(
        1,
        1,
        &[],
        format!("tree {tree}\nauthor S <s@example.com> 1 +0000\ncommitter S <s@example.com> 1 +0000\n\nx\n").as_bytes(),
    )
}
fn tree(n: u8, items: &[(&str, &str, u8)]) -> Entry {
    let mut d = vec![];
    for (mode, name, id) in items {
        d.extend(format!("{mode} {name}\0").as_bytes());
        d.extend([*id; 20]);
    }
    entry(n, 2, &[], &d)
}
/// The error, or the words of the only step.
fn ask(name: &str, all: Vec<Entry>) -> Result<Vec<(String, i64)>, String> {
    let lab = Lab::new(name);
    build(&lab, all);
    let l = list(&lab.0, &Wish::default()).map_err(|e| e.to_string())?;
    Ok(l.counts(0, &Progress::new(1)).unwrap().into_iter().collect())
}

#[test]
fn a_right_one() {
    // The difference copies "hello " and inserts "you".
    let delta = [8, 9, 0x90, 6, 3, b'y', b'o', b'u'];
    let all = vec![
        commit(2),
        tree(2, &[("100644", "a", 3), ("100644", "b", 4)]),
        entry(3, 3, &[], b"hello me"),
        entry(4, 7, &[3; 20], &delta),
    ];
    assert_eq!(ask("right", all).unwrap(), [("hello".into(), 2), ("me".into(), 1), ("you".into(), 1)]);
}

#[test]
fn circles() {
    let delta = [2, 2, 0x90, 2];
    let files = [("100644", "a", 3), ("100644", "b", 4)];
    let e =
        ask("circle", vec![commit(2), tree(2, &files), entry(3, 7, &[4; 20], &delta), entry(4, 7, &[3; 20], &delta)]);
    assert!(e.unwrap_err().contains("circle"));
    // A folder that is in itself, and a folder that is a difference to itself.
    let e = ask("inside", vec![commit(2), tree(2, &[("40000", "a", 2)])]);
    assert!(e.unwrap_err().contains("without end"));
    let e = ask("self", vec![commit(2), entry(2, 7, &[2; 20], &delta)]);
    assert!(e.unwrap_err().contains("circle"));
    let e = ask("vendor", vec![commit(2), tree(2, &[("40000", "vendor", 3)]), tree(3, &[("40000", "a", 3)])]);
    assert!(e.unwrap_err().contains("without end"));
    // Thirty small folders, each with four times the next one: 4^30 files.
    let bomb: Vec<Entry> = (2..32)
        .map(|n| tree(n, &[("40000", "a", n + 1), ("40000", "b", n + 1), ("40000", "c", n + 1), ("40000", "d", n + 1)]))
        .collect();
    let mut all = vec![commit(2), tree(32, &[("100644", "x", 33)]), entry(33, 3, &[], b"boom")];
    all.extend(bomb);
    assert!(ask("bomb", all).unwrap_err().contains("20 million"));
    // A commit that is its own parent.
    let id = "01".repeat(20);
    let mut c = commit(2);
    c.data = format!("tree {}\nparent {id}\ncommitter S <s@example.com> 1 +0000\n\nx\n", "02".repeat(20)).into_bytes();
    c.says = c.data.len() as u64;
    assert!(ask("parent", vec![c, tree(2, &[])]).unwrap_err().contains("circle"));
}

#[test]
fn lies() {
    for (name, says) in [("small", 3), ("large", 9_000), ("huge", 1 << 40), ("giant", u64::MAX >> 5)] {
        let mut blob = entry(3, 3, &[], b"hello me");
        blob.says = says;
        let e = ask(name, vec![commit(2), tree(2, &[("100644", "a", 3)]), blob]);
        assert!(e.is_err(), "{name}: {e:?}");
    }
    // A difference that wants 1 TB.
    let mut d = vec![8];
    let mut n = 1u64 << 40;
    while n > 127 {
        d.push(n as u8 | 128);
        n >>= 7;
    }
    d.push(n as u8);
    d.extend([0x90, 6]);
    let all = vec![commit(2), tree(2, &[("100644", "a", 4)]), entry(3, 3, &[], b"hello me"), entry(4, 7, &[3; 20], &d)];
    assert!(ask("wants", all).is_err());
    // A file that is a commit, and names with signs that a terminal obeys.
    let all = vec![commit(2), tree(2, &[("100644", "a\u{1b}[2J", 3)]), entry(3, 3, &[], b"ok")];
    assert_eq!(ask("signs", all).unwrap(), [("ok".into(), 1)]);
    assert!(Oid::from_hex("zz", OidKind::Sha1).is_none());
}
