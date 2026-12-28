//! Small invented repositories, made with git, and a slow count that only trusts git.
#![allow(dead_code)]
use grepback_core::list::{List, Wish};
use grepback_core::skip::Skip;
use grepback_core::{words, Error, Progress};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Dice(pub u64);
impl Dice {
    pub fn to(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

pub struct Lab(pub PathBuf);
impl Lab {
    pub fn new(name: &str) -> Lab {
        let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Lab(p)
    }
    pub fn init(name: &str, more: &[&str]) -> Lab {
        let l = Lab::new(name);
        l.git(&[&["init", "-q", "-b", "main"], more].concat());
        l
    }
    pub fn git(&self, a: &[&str]) -> String {
        git(&self.0, a)
    }
    pub fn write(&self, path: &str, text: &[u8]) {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    pub fn commit(&self, title: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", title]);
    }
    /// A history with branches, renames, copies, empty commits, other scripts and files that come and go.
    pub fn live(&self, dice: &mut Dice, steps: usize) {
        const WORDS: [&str; 16] = [
            "useState",
            "old_name",
            "newName",
            "x",
            "return",
            "كلمة",
            "错误码",
            "straße",
            "TODO",
            "foo.bar",
            "raise ValueError(",
            "\t",
            "  ",
            "🙂",
            "a",
            "0x1F",
        ];
        let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for step in 0..steps {
            if dice.to(9) == 0 && step > 2 {
                let b = format!("b{}", self.git(&["rev-list", "--count", "--all"]));
                self.git(&["checkout", "-q", "-b", &b]);
                self.write(&format!("side/{b}.txt"), format!("only_on_{b} useState newName\n").as_bytes());
                self.commit("on a branch");
                self.git(&["checkout", "-q", "main"]);
                self.write(&format!("other{}.txt", step % 3), format!("meanwhile {step}\n").as_bytes());
                self.commit("meanwhile");
                self.git(&["merge", "-q", "--no-ff", "-m", "merge a branch", &b]);
                continue;
            }
            for _ in 0..1 + dice.to(3) {
                let path = ["a.js", "src/b.py", "src/deep/c.txt", "d", "src/e"][dice.to(5)].to_string();
                let lines = texts.entry(path.clone()).or_default();
                for _ in 0..1 + dice.to(6) {
                    let line: Vec<&str> = (0..dice.to(8)).map(|_| WORDS[dice.to(WORDS.len())]).collect();
                    let at = dice.to(lines.len() + 1);
                    match dice.to(3) {
                        0 if at < lines.len() => drop(lines.remove(at)),
                        _ => lines.insert(at, line.join([" ", "", "_", "\n"][dice.to(4)])),
                    }
                }
                let text = lines.join(if dice.to(9) == 0 { "\r\n" } else { "\n" });
                match dice.to(12) {
                    0 => {
                        let _ = std::fs::remove_file(self.0.join(&path));
                    }
                    1 => {
                        self.write(&format!("copy{}", dice.to(3)), text.as_bytes());
                        self.write(&path, text.as_bytes());
                    }
                    _ => self.write(&path, text.as_bytes()),
                }
            }
            self.commit(&format!("step {step}"));
        }
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn git(dir: &Path, a: &[&str]) -> String {
    String::from_utf8_lossy(&git_bytes(dir, a)).trim_end().to_string()
}
pub fn git_bytes(dir: &Path, a: &[&str]) -> Vec<u8> {
    let o = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Sara", "-c", "user.email=sara@example.com", "-c", "commit.gpgsign=false"])
        .args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "protocol.file.allow=always",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
            "-c",
            "core.longpaths=true",
        ])
        .args(a)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr));
    o.stdout
}

pub type Counts = BTreeMap<String, i64>;
/// All words of all files of a commit, as git gives them.
/// `out`: files that are left out for their whole stay.
pub fn slowly(dir: &Path, commit: &str, skip: Skip, out: &HashSet<Vec<u8>>) -> Counts {
    let mut n = Counts::new();
    for entry in
        git_bytes(dir, &["ls-tree", "-r", "-z", "--full-tree", commit]).split(|b| *b == 0).filter(|e| !e.is_empty())
    {
        let tab = entry.iter().position(|b| *b == b'\t').unwrap();
        let head = String::from_utf8_lossy(&entry[..tab]).into_owned();
        let head: Vec<&str> = head.split(' ').collect();
        let name = entry[tab + 1..].rsplit(|b| *b == b'/').next().unwrap();
        let copied = entry[tab + 1..].split(|b| *b == b'/').rev().skip(1).any(|f| skip.folder(f).is_some());
        if !head[0].starts_with("100") || copied || skip.file(name).is_some() {
            continue;
        }
        if out.contains(&entry[tab + 1..]) {
            continue;
        }
        let text = git_bytes(dir, &["cat-file", "blob", head[2]]);
        if skip.content(&text, text.len()).is_none() {
            words::all(&text, &mut |w| *n.entry(String::from_utf8_lossy(w).into_owned()).or_default() += 1);
        }
    }
    n
}
/// The rule of the whole stay, written down a second time: for each step the files that content leaves out then, before
/// or later in the same stay.
pub fn stays(dir: &Path, line: &[&str], skip: Skip) -> Vec<HashSet<Vec<u8>>> {
    let mut known: BTreeMap<String, bool> = BTreeMap::new();
    let mut there: Vec<BTreeMap<Vec<u8>, bool>> = vec![];
    for commit in line {
        let mut now = BTreeMap::new();
        for entry in git_bytes(dir, &["ls-tree", "-r", "-z", "--full-tree", commit]).split(|b| *b == 0) {
            let Some(tab) = entry.iter().position(|b| *b == b'\t') else { continue };
            let head = String::from_utf8_lossy(&entry[..tab]).into_owned();
            let head: Vec<&str> = head.split(' ').collect();
            if !head[0].starts_with("100") {
                continue;
            }
            let bad = *known.entry(head[2].to_string()).or_insert_with(|| {
                let text = git_bytes(dir, &["cat-file", "blob", head[2]]);
                skip.content(&text, text.len()).is_some()
            });
            now.insert(entry[tab + 1..].to_vec(), bad);
        }
        there.push(now);
    }
    // Forward and backward: once bad, bad as long as the file is there without a break.
    let n = there.len();
    for k in (1..n).chain((0..n.saturating_sub(1)).rev().map(|k| k + n)) {
        let (to, from) = if k < n { (k, k - 1) } else { (k - n, k - n + 1) };
        let bad: Vec<Vec<u8>> = there[from].iter().filter(|x| *x.1).map(|x| x.0.clone()).collect();
        for path in bad {
            there[to].entry(path).and_modify(|b| *b = true);
        }
    }
    there.into_iter().map(|t| t.into_iter().filter(|x| x.1).map(|x| x.0).collect()).collect()
}
pub fn list(dir: &Path, wish: &Wish) -> Result<List, Error> {
    // A bare repository below this project would get its list in the cache of the person who runs the tests.
    let bare = !dir.join(".git").exists();
    let place = wish.place.clone().or_else(|| bare.then(|| dir.to_path_buf()));
    List::open(dir, &Wish { place, ..wish.clone() }, &Progress::new(4))
}
/// Compares every step of the main line with git.
pub fn right(dir: &Path, wish: &Wish) -> List {
    let l = list(dir, wish).unwrap();
    let tip = if wish.tip.is_empty() { "HEAD" } else { &wish.tip };
    let line = git(dir, &["rev-list", "--first-parent", "--reverse", tip]);
    let line: Vec<&str> = line.lines().collect();
    assert_eq!(l.steps(), line.len());
    let mut out = stays(dir, &line, wish.skip);
    let below = |path: &[u8], not: &String| {
        path.strip_prefix(not.trim_end_matches('/').as_bytes()).is_some_and(|r| matches!(r, [] | [b'/', ..]))
    };
    for (commit, out) in line.iter().zip(&mut out).filter(|_| !wish.not.is_empty()) {
        let all = git_bytes(dir, &["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit]);
        out.extend(all.split(|b| *b == 0).filter(|p| wish.not.iter().any(|n| below(p, n))).map(<[u8]>::to_vec));
    }
    for (k, commit) in line.iter().enumerate() {
        assert_eq!(l.id(k).hex(l.repo.kind), *commit);
        let ours = l.counts(k as u32, &Progress::new(2)).unwrap();
        assert_eq!(ours, slowly(dir, commit, wish.skip, &out[k]), "step {k} of {}", dir.display());
    }
    l
}
