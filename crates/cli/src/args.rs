//! The command line. The first thing that is typed is always a word: `grepback new` shows the life of the word "new".
//! Everything else starts with a dash.

use crate::shell::below;
use grepback_core::ask::How;
use grepback_core::skip::{Reason, Skip, REASONS};
use std::path::PathBuf;

pub const HELP: &str = "\
grepback: type any word and see its life in a project

  grepback WORD [WORD] [WORD]     when it came, how often it was used, when it left
  grepback WORD --why             the change that took it out: the message, the last lines
  grepback OLD --to NEW           the old name beside the new one, and when the old one will be gone
  grepback WORD [WORD ...] --was  one short answer: is it here, was it here, why did it go
  grepback --new [WHEN]           what came for the first time and what went (default: 7d)
  grepback --page FILE.html       the whole history as one page, for any browser
  grepback --page FOLDER/         the same in parts, for the web: it loads only what it shows

For build machines (they end with 1 when there is more of it than allowed)
  grepback OLD --at-most N        not more than N times
  grepback OLD --base REV         not more than in the branch, version or commit REV
  They read commits, not changes that are not committed yet.

More about a word
  --came                          how it came, not how it left
  --at REV                        what the change REV did with it
  --commits                       every commit that changed its number, on all merged branches

Which words
  -i, --ignore-case               useeffect is also useEffect
  -p, --part                      effect is also in useEffect and side_effect
  -s, --start                     all words that start with it
  \"raise ValueError(\"             a piece of text is looked up as it stands

Which history
  -C DIR                          the project (default: this folder)
  --tip REV                       a branch, version or commit instead of the newest change
  --only PATH                     only files below this path (can be given again)
  --not PATH                      no files below this path (can be given again)
  --with KIND[,KIND]              count also: lock, copies, minified, binary, large, or all
  --without missing               leave out versions of files that are not on this computer
  --left-out                      the files that were not counted, and why

How it answers
  --json                          for programs
  --all                           --new: also data, tests, numbers and very short words
  --most N                        --new: so many words; --page: so many bytes
  --least N                       --page: only words that were there N times at once
  --title, --url, --link, --tales FILE     --page: name, address, address of a change, own sentences
  --public, --licence TEXT        --page: for a project of others: no messages, no lines of code, and it says so
  --points N  --threads N  --ascii  --no-color

The list of words
  --list                          where it lies, how large it is, how it was made
  --forget                        deletes it
  --list-dir DIR                  keeps it in DIR/grepback
  --fresh, --prove                makes it again; --prove also compares every object with its name

It only reads your project. It writes its list of words into .git/grepback, and a page to where you say.
A list that came with a project from a stranger is as good as the stranger: --fresh makes a new one.
WHEN is a day (2026-12-01), a time (7d, 2w, 3m, 1y), a branch, a version or a commit.
A word that starts with a dash goes behind -- at the end.";

#[derive(Clone, Default, Debug)]
pub struct Args {
    /// "" for the life of words, else what was asked with a dash.
    pub command: &'static str,
    pub words: Vec<String>,
    pub how: How,
    pub dir: Option<PathBuf>,
    pub tip: String,
    pub only: Vec<String>,
    pub not: Vec<String>,
    pub skip: Skip,
    pub json: bool,
    pub came: bool,
    pub at: Option<String>,
    pub to: Option<String>,
    pub since: Option<String>,
    pub all: bool,
    pub points: Option<usize>,
    pub threads: Option<usize>,
    pub place: Option<PathBuf>,
    pub fresh: bool,
    pub prove: bool,
    pub no_color: bool,
    pub ascii: bool,
    pub base: Option<String>,
    pub at_most: Option<i64>,
    pub out: Option<PathBuf>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub link: Option<String>,
    pub tales: Option<PathBuf>,
    pub public: bool,
    pub licence: Option<String>,
    pub most: Option<usize>,
    pub least: Option<usize>,
    pub help: bool,
    pub version: bool,
}

pub fn parse(given: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut given = given.peekable();
    // What was asked, and with which sign. Two different questions at once have no answer.
    let mut asked: Option<(&'static str, String)> = None;
    while let Some(x) = given.next() {
        if !x.starts_with('-') || x == "-" {
            a.words.push(x);
            continue;
        }
        if x == "--" {
            a.words.extend(given);
            break;
        }
        let (name, mut value) = match x.split_once('=') {
            Some((n, v)) if x.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (x.clone(), None),
        };
        let command = match name.as_str() {
            "--why" | "--came" | "--at" => "why",
            "--to" => "to",
            "--new" => "new",
            "--page" => "page",
            "--at-most" | "--base" => "check",
            "--commits" => "commits",
            "--was" => "was",
            "--left-out" => "left",
            "--list" => "list",
            "--forget" => "forget",
            "--proof-counts" => "counts",
            "--proof-hits" => "hits",
            _ => "",
        };
        if !command.is_empty() {
            if let Some((other, sign)) = asked.as_ref().filter(|o| o.0 != command) {
                let _ = other;
                return Err(format!("{sign} and {name} are two questions. Ask one after the other"));
            }
            asked = Some((command, name.clone()));
            a.command = command;
        }
        if name == "--new" {
            // The time may be left out.
            a.since = value.take().or_else(|| given.next_if(|v| !v.starts_with('-')));
            continue;
        }
        let mut need = || value.take().or_else(|| given.next()).ok_or(format!("{name} needs a value"));
        let number = |v: String| v.parse::<i64>().ok().filter(|n| *n >= 0).ok_or(format!("{v} is not a number"));
        match name.as_str() {
            "-h" | "--help" => a.help = true,
            "-V" | "--version" => a.version = true,
            "-i" | "--ignore-case" => a.how = How::AnyCase,
            "-p" | "--part" => a.how = How::Part,
            "-s" | "--start" => a.how = How::Start,
            "-C" => a.dir = Some(need()?.into()),
            "--tip" => a.tip = need()?,
            "--only" => a.only.push(below(&need()?, cfg!(windows))),
            "--not" => a.not.push(below(&need()?, cfg!(windows))),
            "--with" | "--without" => {
                for kind in need()?.split(',') {
                    let r = REASONS.into_iter().find(|r| r.key() == kind && *r != Reason::Asked);
                    match (r, name.as_str()) {
                        (Some(r), "--with") => a.skip = a.skip.without(r),
                        (Some(r), _) => a.skip = a.skip.also(r),
                        (None, "--with") if kind == "all" => a.skip = Skip(0),
                        _ => return Err(format!("{name} does not know '{kind}'")),
                    }
                }
            }
            "--json" => a.json = true,
            "--why" | "--was" | "--commits" | "--left-out" | "--list" | "--forget" | "--proof-counts"
            | "--proof-hits" => {}
            "--came" => a.came = true,
            "--at" => a.at = Some(need()?),
            "--to" => a.to = Some(need()?),
            "--all" => a.all = true,
            "--points" => a.points = Some((number(need()?)? as usize).clamp(1, 10_000)),
            "--threads" => a.threads = Some((number(need()?)? as usize).clamp(1, 1024)),
            "--list-dir" => a.place = Some(need()?.into()),
            "--fresh" => a.fresh = true,
            "--prove" => a.prove = true,
            "--no-color" => a.no_color = true,
            "--ascii" => a.ascii = true,
            "--base" => a.base = Some(need()?),
            "--at-most" => a.at_most = Some(number(need()?)?),
            "--page" => a.out = Some(need()?.into()),
            "--title" => a.title = Some(need()?),
            "--url" => a.url = Some(need()?),
            "--link" => a.link = Some(need()?),
            "--tales" => a.tales = Some(need()?.into()),
            "--public" => a.public = true,
            "--licence" => a.licence = Some(need()?),
            "--most" => a.most = Some(number(need()?)? as usize),
            "--least" => a.least = Some(number(need()?)? as usize),
            _ => return Err(format!("unknown option {x}. A word that starts with a dash goes behind --")),
        }
        if value.is_some() {
            return Err(format!("{name} takes no value"));
        }
    }
    // Without a page these would be thrown away without a word.
    let of_page = [
        ("--public", a.public),
        ("--licence", a.licence.is_some()),
        ("--title", a.title.is_some()),
        ("--url", a.url.is_some()),
        ("--link", a.link.is_some()),
        ("--tales", a.tales.is_some()),
        ("--least", a.least.is_some()),
    ];
    if let Some((name, _)) = of_page.iter().find(|x| x.1 && a.command != "page") {
        return Err(format!("{name} belongs to --page: grepback --page FILE.html {name} ..."));
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Result<Args, String> {
        parse(s.split(' ').map(str::to_string))
    }
    #[test]
    fn reads() {
        let a = p("useEffect --why --only=src --json -C /x").unwrap();
        assert_eq!((a.command, a.words[0].as_str(), a.only[0].as_str(), a.json), ("why", "useEffect", "src", true));
        // Every word can be asked for, also those that look like a command.
        for w in ["why", "new", "list", "page", "check", "to"] {
            let a = p(w).unwrap();
            assert_eq!((a.command, a.words), ("", vec![w.to_string()]));
        }
        assert_eq!(p("-- --why").unwrap().words, ["--why"]);
        let a = p("getUser --to fetchUser").unwrap();
        assert_eq!((a.command, a.words.len(), a.to.as_deref()), ("to", 1, Some("fetchUser")));
        assert_eq!(p("--new").unwrap().since, None);
        assert_eq!(p("--new --json").unwrap().since, None);
        assert_eq!(p("--new v2.1 --json").unwrap().since.as_deref(), Some("v2.1"));
        assert_eq!(p("a --with lock,minified").unwrap().skip, Skip(0b11010));
        assert_eq!(p("a --why --came --at x").unwrap().command, "why");
        // The new ones of version 1.
        let a = p("cache redis --was --json").unwrap();
        assert_eq!((a.command, a.words.len(), a.json), ("was", 2, true));
        assert_eq!(p("--was cache").unwrap().words, ["cache"]);
        let a = p("--page out/ --not ./tests --not=deps --public --licence MIT").unwrap();
        assert_eq!(
            (a.command, a.not, a.public, a.licence.as_deref()),
            ("page", vec!["tests".into(), "deps".into()], true, Some("MIT"))
        );
        for bad in [
            "a --with asked",
            "a --was --why",
            "a --not",
            "a --public",
            "a --least 3",
            "a --why --licence MIT",
            "--new --title x",
            "--nonsense",
            "a --tip",
            "a --with cats",
            "a --at-most -3",
            "a --json=1",
            "a --why --new",
            "a --why --to b",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }
}
