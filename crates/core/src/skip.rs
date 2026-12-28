//! Files whose words nobody wrote by hand are left out. What was left out is always named, and can be switched on.

/// Why a file is not counted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Reason {
    /// Lists of exact versions that a package manager writes.
    Lock,
    /// Folders with copies of other projects.
    Copies,
    /// Squeezed or generated: the name says so, or a line is longer than 5,000 bytes.
    Minified,
    /// A zero byte among the first 8,000 (the rule git uses).
    Binary,
    /// More than 2 MB.
    Large,
    /// Not on this computer (partial clone).
    Missing,
    /// Somebody named this path with `--not` ([`crate::list::Wish::not`]). No bit in [`Skip`] switches it.
    Asked,
}
pub const REASONS: [Reason; 7] =
    [Reason::Lock, Reason::Copies, Reason::Minified, Reason::Binary, Reason::Large, Reason::Missing, Reason::Asked];

impl Reason {
    /// The word for `--with` and for JSON.
    pub fn key(self) -> &'static str {
        ["lock", "copies", "minified", "binary", "large", "missing", "asked"][self as usize]
    }
    pub fn text(self) -> &'static str {
        [
            "lock files",
            "folders with copies of other projects",
            "files that are minified or have a very long line",
            "binary files",
            "files over 2 MB",
            "files that are not on this computer",
            "left out on purpose",
        ][self as usize]
    }
}

/// The rules in force, one bit for each reason.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Skip(pub u8);
impl Default for Skip {
    fn default() -> Self {
        Skip(0b11111)
    }
}
impl Skip {
    pub fn has(self, r: Reason) -> bool {
        self.0 >> r as u8 & 1 == 1
    }
    pub fn without(self, r: Reason) -> Skip {
        Skip(self.0 & !(1 << r as u8))
    }

    pub fn also(self, r: Reason) -> Skip {
        Skip(self.0 | 1 << r as u8)
    }

    /// Is this folder left out as a whole?
    pub fn folder(self, name: &[u8]) -> Option<Reason> {
        let copy = matches!(
            name,
            b"node_modules"
                | b"bower_components"
                | b"vendor"
                | b"third_party"
                | b"third-party"
                | b"thirdparty"
                | b"Godeps"
        );
        (copy && self.has(Reason::Copies)).then_some(Reason::Copies)
    }
    /// Does the name of a file say that nobody wrote it?
    pub fn file(self, name: &[u8]) -> Option<Reason> {
        const LOCKS: [&[u8]; 23] = [
            b"package-lock.json",
            b"npm-shrinkwrap.json",
            b"yarn.lock",
            b"pnpm-lock.yaml",
            b"bun.lock",
            b"bun.lockb",
            b"deno.lock",
            b"Cargo.lock",
            b"poetry.lock",
            b"uv.lock",
            b"pdm.lock",
            b"Pipfile.lock",
            b"Gemfile.lock",
            b"composer.lock",
            b"go.sum",
            b"go.work.sum",
            b"flake.lock",
            b"mix.lock",
            b"Podfile.lock",
            b"pubspec.lock",
            b"packages.lock.json",
            b"Package.resolved",
            b"gradle.lockfile",
        ];
        if self.has(Reason::Lock) && LOCKS.contains(&name) {
            return Some(Reason::Lock);
        }
        const SMALL: [&[u8]; 6] = [b".min.js", b".min.mjs", b".min.css", b".js.map", b".mjs.map", b".css.map"];
        (self.has(Reason::Minified) && SMALL.iter().any(|e| name.ends_with(e))).then_some(Reason::Minified)
    }
    /// Does the content say so? `head` is the beginning of the file, `size` its whole length.
    pub fn content(self, head: &[u8], size: usize) -> Option<Reason> {
        if self.has(Reason::Binary) && head[..head.len().min(8000)].contains(&0) {
            return Some(Reason::Binary);
        }
        if self.has(Reason::Large) && size > LARGE {
            return Some(Reason::Large);
        }
        (self.has(Reason::Minified) && long_line(head)).then_some(Reason::Minified)
    }
}
pub const LARGE: usize = 2 << 20;
/// So much of a file must be known for `content`.
pub const HEAD: usize = LOOK + LINE;
const LINE: usize = 5000;
const LOOK: usize = 64 << 10;

/// A line with more than 5,000 bytes that starts in the first 64 KB. It jumps from line end to line end and reads little.
fn long_line(text: &[u8]) -> bool {
    let mut at = 0;
    while at < LOOK && at + LINE < text.len() {
        match text[at..=at + LINE].iter().rposition(|&b| b == b'\n') {
            Some(n) => at += n + 1,
            None => return true,
        }
    }
    false
}

/// One line of the list of files that were left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// A folder ends with `/`.
    pub path: String,
    pub reason: Reason,
    /// The steps at which it changed, and by how many files it grew (0: only its content changed).
    pub hits: Vec<(u32, i32)>,
}
impl Left {
    /// How many files of it are there at the end. 0: it is gone.
    pub fn now(&self) -> i32 {
        self.hits.iter().map(|h| h.1).sum()
    }
}
/// Puts the finds of all threads in order: one line for each path and reason, one number for each step.
pub fn in_order(found: impl IntoIterator<Item = Left>) -> Vec<Left> {
    let mut all: Vec<Left> = found.into_iter().collect();
    all.sort_unstable_by(|a, b| (a.reason, &a.path).cmp(&(b.reason, &b.path)));
    all.dedup_by(|b, a| {
        let same = (a.reason, &a.path) == (b.reason, &b.path);
        if same {
            a.hits.append(&mut b.hits);
        }
        same
    });
    for l in &mut all {
        l.hits.sort_unstable_by_key(|h| h.0);
        l.hits.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 += b.1;
            }
            same
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let s = Skip::default();
        assert_eq!(s.file(b"Cargo.lock"), Some(Reason::Lock));
        assert_eq!(s.file(b"a.min.js"), Some(Reason::Minified));
        assert_eq!(s.file(b"admin.js"), None);
        assert_eq!(s.without(Reason::Lock).file(b"Cargo.lock"), None);
        assert_eq!(s.content(b"ab\0", 3), Some(Reason::Binary));
        let line = |n: usize| [vec![b'x'; n], vec![b'\n']].concat();
        assert_eq!(s.content(&[line(10), line(5000), line(3)].concat(), 5000), None);
        assert_eq!(s.content(&[line(10), line(5001), line(3)].concat(), 5000), Some(Reason::Minified));
        assert_eq!(s.content(&vec![b'x'; 5001], 5001), Some(Reason::Minified));
        assert_eq!(s.content(&vec![b'x'; 5000], 5000), None);
    }
}
