//! What a word is, and which words two versions of a file do not share.
//!
//! A word is an unbroken run of letters, digits and `_`, in any script: `useEffect`, `snake_case`, `x86`, `كلمة`, `straße`.
//! Upper and lower case are kept. Parts of names (`Effect` in `useEffect`) are a matter of the question, not of the list.
//! In scripts without spaces (Chinese, Japanese, Thai ...) each character and each pair of neighbours is a word.

use crate::letters::{PAIRS, TIGHT, WORD};
use grepback_git::delta::Same;

/// A run longer than this is data, not a word.
pub const LONGEST: usize = 100;

/// Bytes that can belong to a word: ASCII letters, digits, `_`, and every byte of other scripts.
/// Whether a run of them ends here can be seen from one single byte. The whole trick rests on that.
static INSIDE: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = i >= 128 || (i as u8).is_ascii_alphanumeric() || i as u8 == b'_';
        i += 1;
    }
    t
};
#[inline(always)]
pub fn inside(b: u8) -> bool {
    INSIDE[b as usize]
}

#[derive(PartialEq, Clone, Copy)]
enum Class {
    Between,
    Word,
    /// A script without spaces.
    Tight,
}
fn listed(table: &[(u32, u32)], c: u32) -> bool {
    let k = table.partition_point(|r| r.1 < c);
    table.get(k).is_some_and(|r| r.0 <= c)
}
fn class(c: char) -> Class {
    let n = c as u32;
    if n < 128 {
        return if inside(n as u8) { Class::Word } else { Class::Between };
    }
    match (listed(&WORD, n), listed(&TIGHT, n)) {
        (false, _) => Class::Between,
        (true, false) => Class::Word,
        (true, true) => Class::Tight,
    }
}
pub fn is_word_char(c: char) -> bool {
    class(c) != Class::Between
}
/// Every character and every pair of neighbours of these scripts is a word.
pub fn is_tight(c: char) -> bool {
    class(c) == Class::Tight
}

/// Each letter with a mark as two signs. `é` can be written in one sign or in two; both look the same on every screen,
/// but for git and for the list they are different words.
pub fn apart(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let mut marks = vec![];
        let mut c = c as u32;
        while let Ok(k) = PAIRS.binary_search_by_key(&c, |p| p.0) {
            marks.push(PAIRS[k].2);
            c = PAIRS[k].1;
        }
        out.extend(std::iter::once(c).chain(marks.into_iter().rev()).filter_map(char::from_u32));
    }
    out
}
/// Small letters without marks: `Sára` is `sara`. To find a name that somebody wrote without them.
pub fn bare(s: &str) -> String {
    apart(s).chars().filter(|c| !matches!(*c as u32, 0x300..=0x36F)).flat_map(char::to_lowercase).collect()
}

/// The same, and Arabic as people type it in a hurry: one form of the alif, no vowel signs, no long stroke, and one form
/// each for the last letters that are often mixed up. `أهلًا` is `اهلا`.
pub fn loose(s: &str) -> String {
    let form = |c: char| match c as u32 {
        0x64B..=0x655 | 0x670 | 0x640 => None,
        0x671 => Some('\u{627}'),
        0x649 => Some('\u{64A}'),
        0x629 => Some('\u{647}'),
        _ => Some(c),
    };
    bare(s).chars().filter_map(form).collect()
}

/// All words of a text.
pub fn all(text: &[u8], give: &mut impl FnMut(&[u8])) {
    runs(text, 0, text.len(), give);
}

/// The words of all runs that start in `from..=to`. `from` must not lie inside a run. Gives back where it stopped.
#[inline]
fn runs(text: &[u8], from: usize, to: usize, give: &mut impl FnMut(&[u8])) -> usize {
    let mut i = from;
    loop {
        while i < text.len() && !inside(text[i]) {
            i += 1;
        }
        if i > to || i >= text.len() {
            return i;
        }
        let start = i;
        let mut high = 0;
        while i < text.len() && inside(text[i]) {
            high |= text[i];
            i += 1;
        }
        let run = &text[start..i];
        if high >= 128 {
            other_scripts(run, give);
        } else if run.len() <= LONGEST {
            give(run);
        }
    }
}

/// A run with bytes outside ASCII can still hold signs that belong to no word: `“quoted”`, `a→b`. Broken bytes separate, too.
#[inline(never)]
fn other_scripts(run: &[u8], give: &mut impl FnMut(&[u8])) {
    let mut word = 0..0;
    let mut last_tight = None;
    let mut at = 0;
    let end = |w: &mut std::ops::Range<usize>, give: &mut dyn FnMut(&[u8])| {
        if w.start < w.end && w.len() <= LONGEST {
            give(&run[w.clone()]);
        }
        *w = 0..0;
    };
    for part in run.utf8_chunks() {
        for c in part.valid().chars() {
            let next = at + c.len_utf8();
            match class(c) {
                Class::Between => {
                    end(&mut word, give);
                    last_tight = None;
                }
                Class::Word => {
                    word = if word.start == word.end { at..next } else { word.start..next };
                    last_tight = None;
                }
                Class::Tight => {
                    end(&mut word, give);
                    give(&run[at..next]);
                    if let Some(before) = last_tight {
                        give(&run[before..next]);
                    }
                    last_tight = Some(at);
                }
            }
            at = next;
        }
        if !part.invalid().is_empty() {
            end(&mut word, give);
            last_tight = None;
            at += part.invalid().len();
        }
    }
    end(&mut word, give);
}

/// Gives the words that `old` and `new` do not share, `-1` for those of `old` and `+1` for those of `new`.
/// A word that stands at the edge of a shared part may be given with both signs. The sum is always exact:
///
/// ```text
/// count(word, new) = count(word, old) + sum of all signs given for this word
/// ```
///
/// Why this is right: take a shared part. A run of word bytes that lies in it *with the byte before it and the byte
/// behind it* is the same run in both files, so it can be left out on both sides. All other runs are given.
pub fn changed(old: &[u8], new: &[u8], same: &mut Vec<Same>, give: &mut impl FnMut(&[u8], i32)) {
    one_to_one(same);
    outside(old, same.iter().map(|s| (s.old, s.old + s.len)), &mut |w| give(w, -1));
    same.sort_unstable_by_key(|s| s.new);
    outside(new, same.iter().map(|s| (s.new, s.new + s.len)), &mut |w| give(w, 1));
}

/// One part of the old file can be copied twice. Only one of the copies may stand for it.
/// Afterwards the parts are in the order of the old file and do not overlap in either file.
fn one_to_one(same: &mut Vec<Same>) {
    same.sort_unstable_by_key(|s| (s.old, s.new));
    let mut end = 0usize;
    for s in same.iter_mut() {
        let cut = end.saturating_sub(s.old).min(s.len);
        (s.old, s.new, s.len) = (s.old + cut, s.new + cut, s.len - cut);
        end = end.max(s.old + s.len);
    }
    // Shorter parts cannot hold a word and its two neighbours.
    same.retain(|s| s.len >= 3);
}

/// The words of all runs that do not lie inside one of the shared parts. The parts are in order and do not overlap.
fn outside(text: &[u8], parts: impl Iterator<Item = (usize, usize)>, give: &mut impl FnMut(&[u8])) {
    // Everything before `done` has been given or left out. It never lies inside a run.
    let mut done = 0;
    let mut hole = 0;
    for (from, to) in parts.chain([(text.len(), text.len())]) {
        // The hole goes from `hole` to `from`. The run that reaches into it from the left belongs to it.
        let mut start = hole;
        while start > done && inside(text[start - 1]) {
            start -= 1;
        }
        done = runs(text, start.max(done), from, give).max(done);
        hole = to;
    }
}

/// How a word of the question is compared with the words of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum How {
    #[default]
    Exact,
    /// Upper and lower case are the same.
    AnyCase,
    /// Also as a part of longer names: `effect` in `useEffect` and `side_effect`.
    Part,
    /// All words that start with it.
    Start,
}

/// A name in its parts: `getHTTPResponse2_old` is `get`, `HTTP`, `Response`, `2`, `old`.
pub fn parts(name: &str) -> Vec<&str> {
    let c: Vec<(usize, char)> = name.char_indices().collect();
    let mut out = vec![];
    let mut from = None;
    for k in 0..=c.len() {
        let here = c.get(k).map(|x| x.1);
        let cut = match (k.checked_sub(1).map(|p| c[p].1), here) {
            (_, None) => true,
            (None, _) => false,
            (Some(p), Some(h)) => {
                p == '_'
                    || h == '_'
                    || p.is_numeric() != h.is_numeric()
                    || h.is_uppercase() && (!p.is_uppercase() || c.get(k + 1).is_some_and(|n| n.1.is_lowercase()))
            }
        };
        let place = c.get(k).map_or(name.len(), |x| x.0);
        if cut {
            if let Some(f) = from.take() {
                out.push(&name[f..place]);
            }
        }
        if from.is_none() && here.is_some_and(|h| h != '_') {
            from = Some(place);
        }
    }
    out
}

/// A piece of text to look for, with everything between its words: `raise ValueError(`, `user-agent`, `a.b`.
/// Where it starts or ends with a word, that word must be whole: `raise Value` is not found in `raise ValueError`.
#[derive(Clone, Debug)]
pub struct Needle {
    text: Vec<u8>,
    starts: bool,
    ends: bool,
    /// Not the text as it stands, but all words that fit to it.
    rule: Option<Rule>,
}
/// A question for many words at once. The same rule for the list, for single files and for build machines.
#[derive(Clone, Debug)]
struct Rule {
    how: How,
    asked: String,
    small: String,
    want: Vec<String>,
}
impl Rule {
    /// How often a word counts for this question.
    fn times(&self, w: &str) -> i64 {
        match self.how {
            How::Exact => (w == self.asked) as i64,
            How::AnyCase if w.is_ascii() && self.asked.is_ascii() => w.eq_ignore_ascii_case(&self.asked) as i64,
            How::AnyCase => (w.to_lowercase() == self.small) as i64,
            How::Start => w.starts_with(&self.asked) as i64,
            How::Part => {
                // A quick look first: most words are shorter.
                if w.len() < self.asked.len() / 2 || self.want.is_empty() {
                    return 0;
                }
                let have: Vec<String> = parts(w).into_iter().map(str::to_lowercase).collect();
                have.windows(self.want.len()).filter(|x| *x == self.want).count() as i64
            }
        }
    }
    fn of_bytes(&self, w: &[u8]) -> i64 {
        std::str::from_utf8(w).map_or(0, |w| self.times(w))
    }
}
/// Whether a needle fits at a place can be seen from this many bytes around it: one character.
const AROUND: usize = 4;

impl Needle {
    pub fn new(s: &str) -> Needle {
        let word = |c: Option<char>| c.is_some_and(|c| class(c) == Class::Word);
        let (starts, ends) = (word(s.chars().next()), word(s.chars().next_back()));
        Needle { text: s.as_bytes().to_vec(), starts, ends, rule: None }
    }
    /// All words that fit to `s` in this way.
    pub fn like(s: &str, how: How) -> Needle {
        let want = parts(s).into_iter().map(str::to_lowercase).collect();
        let rule = Rule { how, asked: s.into(), small: s.to_lowercase(), want };
        Needle { rule: (how != How::Exact).then_some(rule), ..Needle::new(s) }
    }
    /// How often one word counts.
    pub fn times(&self, w: &str) -> i64 {
        self.rule.as_ref().map_or((w.as_bytes() == self.text) as i64, |r| r.times(w))
    }
    /// Places in `text` at which it starts, from `from` on and before `to`.
    pub fn places(&self, text: &[u8], from: usize, to: usize, give: &mut impl FnMut(usize)) {
        if let Some(r) = &self.rule {
            // Every word is a part of `text`, so its place is the distance between the two.
            all(text, &mut |w| {
                let at = w.as_ptr() as usize - text.as_ptr() as usize;
                if (from..to).contains(&at) {
                    (0..r.of_bytes(w)).for_each(|_| give(at));
                }
            });
            return;
        }
        let Some(&first) = self.text.first() else { return };
        let end = to.min((text.len() + 1).saturating_sub(self.text.len()));
        let mut at = from;
        while at < end {
            let Some(n) = text[at..end].iter().position(|&b| b == first) else { return };
            at += n;
            if text[at..].starts_with(&self.text) && self.whole(text, at) {
                give(at);
            }
            at += 1;
        }
    }
    fn whole(&self, text: &[u8], at: usize) -> bool {
        let word = |c: char| class(c) == Class::Word;
        let before = || {
            let b = &text[at.saturating_sub(AROUND)..at];
            // The last character: the shortest end of these bytes that is one.
            (1..=b.len()).find_map(|n| std::str::from_utf8(&b[b.len() - n..]).ok()).and_then(|s| s.chars().next_back())
        };
        let after = || {
            let b = &text[at + self.text.len()..];
            (1..=b.len().min(AROUND)).find_map(|n| std::str::from_utf8(&b[..n]).ok()).and_then(|s| s.chars().next())
        };
        !(self.starts && before().is_some_and(word) || self.ends && after().is_some_and(word))
    }
    pub fn count(&self, text: &[u8]) -> i64 {
        let mut n = 0;
        self.places(text, 0, text.len(), &mut |_| n += 1);
        n
    }
    /// How much larger its number is in `new` than in `old`. The same thought as in [`changed`].
    pub fn change(&self, old: &[u8], new: &[u8], same: &mut Vec<Same>) -> i64 {
        if let Some(r) = &self.rule {
            let mut n = 0;
            changed(old, new, same, &mut |w, sign| n += sign as i64 * r.of_bytes(w));
            return n;
        }
        one_to_one(same);
        let mut n = 0;
        self.outside(old, same.iter().map(|s| (s.old, s.old + s.len)), &mut |_| n -= 1);
        same.sort_unstable_by_key(|s| s.new);
        self.outside(new, same.iter().map(|s| (s.new, s.new + s.len)), &mut |_| n += 1);
        n
    }
    fn outside(&self, text: &[u8], parts: impl Iterator<Item = (usize, usize)>, give: &mut impl FnMut(usize)) {
        let (mut done, mut hole) = (0, 0usize);
        for (from, to) in parts.chain([(text.len(), text.len())]) {
            let start = hole.saturating_sub(self.text.len() + AROUND - 1).max(done);
            let end = (from + AROUND).max(start);
            self.places(text, start, end, give);
            done = end;
            hole = to;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn list(s: &str) -> Vec<String> {
        let mut v = vec![];
        all(s.as_bytes(), &mut |w| v.push(String::from_utf8(w.to_vec()).unwrap()));
        v
    }
    #[test]
    fn words_of_many_scripts() {
        assert_eq!(list("if (x_1 != useEffect) return;"), ["if", "x_1", "useEffect", "return"]);
        assert_eq!(list("“كلمة”، سَلام → ok"), ["كلمة", "سَلام", "ok"]);
        assert_eq!(list("straße naïve"), ["straße", "naïve"]);
        assert_eq!(list("错误码v2。对"), ["错", "误", "错误", "码", "误码", "v2", "对"]);
        assert_eq!(list("می\u{200c}خواهم"), ["می\u{200c}خواهم"]);
        assert_eq!(list("✔️ done 1️⃣"), ["done", "1"]);
        assert!(list(&"a".repeat(101)).is_empty());
        let mut v = vec![];
        all(b"caf\xE9 au lait \xFFx", &mut |w| v.push(w.to_vec()));
        assert_eq!(v, [&b"caf"[..], b"au", b"lait", b"x"]);
    }

    #[test]
    fn needles_want_whole_words() {
        let n = |s: &str, t: &str| Needle::new(s).count(t.as_bytes());
        assert_eq!(n("raise ValueError(", "raise ValueError('x'); praise ValueError(1)"), 1);
        assert_eq!(n("foo", "foo foo_ xfoo “foo” éfoo fooé foo"), 3);
        assert_eq!(n("user-agent", "user-agent, user-agents, super user-agent"), 2);
        assert_eq!(n("错误码", "一错误码二"), 1);
        // For one word both ways to count agree.
        let mut k = 0;
        all("foo.foo(foo_1) ofoo é foo".as_bytes(), &mut |w| k += (w == b"foo") as i64);
        assert_eq!(k, n("foo", "foo.foo(foo_1) ofoo é foo"));
    }

    #[test]
    fn needles_for_many_words() {
        let n = |s: &str, how, t: &str| Needle::like(s, how).count(t.as_bytes());
        assert_eq!(n("oldname", How::AnyCase, "oldName OldName my_oldName ÉoldName"), 2);
        assert_eq!(n("name", How::Part, "oldName OldName my_oldName username NameName"), 5);
        assert_eq!(n("old", How::Start, "oldName OldName old"), 2);
        assert_eq!(n("ÉCOLE", How::AnyCase, "école Ecole École"), 2);
        assert_eq!(n("oldName", How::Exact, "oldName OldName"), 1);
    }
    #[test]
    fn names_have_parts() {
        assert_eq!(parts("getHTTPResponse2_old"), ["get", "HTTP", "Response", "2", "old"]);
        assert_eq!(parts("useEffect"), ["use", "Effect"]);
        assert_eq!(parts("__SNAKE_case__"), ["SNAKE", "case"]);
        assert_eq!(parts("كلمة_أخرى"), ["كلمة", "أخرى"]);
        assert_eq!(parts("ÉcoleNormale"), ["École", "Normale"]);
    }

    #[test]
    fn letters_with_marks() {
        assert_eq!(apart("caf\u{e9}"), "cafe\u{301}");
        assert_eq!(apart("\u{1ed9}"), "o\u{323}\u{302}");
        assert_eq!(apart("\u{623}"), "\u{627}\u{654}");
        assert_eq!(bare("S\u{e1}ra EX\u{c4}MPLE"), "sara example");
        assert!(PAIRS.windows(2).all(|p| p[0].0 < p[1].0));
    }

    /// A small dice, so that every run of the tests is the same.
    pub struct Dice(pub u64);
    impl Dice {
        pub fn to(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n.max(1) as u64) as usize
        }
    }

    /// Any copies in any order, overlapping, double, cut in the middle of words and characters.
    #[test]
    fn changed_words_are_exact() {
        let mut d = Dice(42);
        let parts = ["foo", "bar", " ", " ", "_", "é", "错", "误", "\n", "(", "ة", "x", "→", "9", "."];
        for round in 0..60_000 {
            let mut old: Vec<u8> = vec![];
            for _ in 0..d.to(40) {
                old.extend(parts[d.to(parts.len())].as_bytes());
            }
            let (mut new, mut same) = (vec![], vec![]);
            for _ in 0..d.to(6) {
                if d.to(3) == 0 {
                    new.extend(parts[d.to(parts.len())].as_bytes());
                } else if !old.is_empty() {
                    let from = d.to(old.len());
                    let len = d.to(old.len() - from) + 1;
                    same.push(Same { old: from, new: new.len(), len });
                    new.extend_from_slice(&old[from..from + len]);
                }
            }
            let mut sum: BTreeMap<Vec<u8>, i32> = BTreeMap::new();
            let mut copy = same.clone();
            changed(&old, &new, &mut same, &mut |w, n| *sum.entry(w.to_vec()).or_default() += n);
            let exact = ["foo", "o_", " ", "foo bar", "é", "(x", "x\nfoo", "错误"].map(|n| (n, How::Exact));
            for (needle, how) in
                exact.into_iter().chain([("FOO", How::AnyCase), ("bar", How::Part), ("fo", How::Start)])
            {
                let n = Needle::like(needle, how);
                let mut same = copy.clone();
                assert_eq!(
                    n.change(&old, &new, &mut same),
                    n.count(&new) - n.count(&old),
                    "{needle:?} {old:?} {new:?}"
                );
            }
            copy.clear();
            all(&old, &mut |w| *sum.entry(w.to_vec()).or_default() += 1);
            all(&new, &mut |w| *sum.entry(w.to_vec()).or_default() -= 1);
            assert!(sum.values().all(|n| *n == 0), "round {round}: {old:?} {new:?} {sum:?}");
        }
    }
}
