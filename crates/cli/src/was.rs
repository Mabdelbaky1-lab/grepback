//! `grepback WORD [WORD ...] --was`: one short answer for a person in a hurry, and for an agent that is about to add
//! something. Is it here, was it here, since when is it gone, why, what came in the same change, was it only tried on a
//! side branch. It never says more than was looked at.
//!
//! The form is fixed (PLAN.md, chapter 4):
//! - Text: at most [`MOST`] letters for each word, the command to read on included. One line for each fact, never broken.
//! - JSON: what [`grepback_core::answer::about`] writes, then `words`, one object for each word:
//!   `word`, `status` ([`grepback_core::answer::status`]), `now`, `came` (step), `gone` (step, `null` while it is here),
//!   `why` (first line of the message of that change, `null` while it is here), `why_commit` (whose message that is: when
//!   a branch was merged, the commit on the branch), `came_back` (how often), `came_in_the_same_change` (at most 3 words),
//!   `on_branches`, `in_uncounted`, `still_in_uncounted_files`, `text` (the same answer as without `--json`).
//! - It ends with 0 when something is known of at least one word, else with 1.

use crate::args::Args;
use crate::draw::{count, date, fit, times};
use crate::{again, beside, no_branch};
use grepback_core::ask::{How, Kind, Life};
use grepback_core::json::Json;
use grepback_core::list::List;
use grepback_core::story::{Elsewhere, Still};
use grepback_core::walk::Step;
use grepback_core::words::{apart, Needle};
use grepback_core::{answer, secret, Error, Progress};

/// Letters of one answer.
pub const MOST: usize = 600;

/// The lines of one answer. When they are too long together, the least important ones go first.
#[derive(Default)]
struct Lines(Vec<(u8, String)>);
impl Lines {
    /// What the answer must not be without.
    fn must(&mut self, s: String) {
        self.0.push((0, s));
    }
    /// The higher `rank`, the sooner it goes.
    fn may(&mut self, rank: u8, s: String) {
        self.0.push((rank, s));
    }
    fn text(mut self) -> String {
        let letters = |l: &[(u8, String)]| l.iter().map(|x| x.1.chars().count() + 1).sum::<usize>();
        while letters(&self.0) > MOST {
            let least = self.0.iter().map(|x| x.0).max().unwrap_or(0);
            if least == 0 {
                break;
            }
            self.0.retain(|x| x.0 != least);
        }
        let all: Vec<String> = self.0.into_iter().map(|x| x.1).collect();
        let all = all.join("\n");
        if all.chars().count() < MOST {
            all
        } else {
            all.chars().take(MOST - 4).collect::<String>() + "..."
        }
    }
}

/// A change that took the word out: its message, and whose message that is.
struct Reason {
    title: String,
    commit: String,
    on_branch: bool,
}
fn reason(l: &List, needle: &Needle, step: u32) -> Result<Reason, Error> {
    let w = l.why(step, needle, Kind::Left)?;
    // "Merge pull request 12" is no reason. The commit on the branch says one.
    Ok(match w.inside {
        Some((id, _, title)) => Reason { title, commit: id.hex(l.repo.kind), on_branch: true },
        None => Reason {
            title: w.message.lines().next().unwrap_or("").to_string(),
            commit: l.id(step as usize).hex(l.repo.kind),
            on_branch: false,
        },
    })
}
fn said(title: &str) -> String {
    if title.trim().is_empty() {
        "(it has no message)".into()
    } else {
        format!("\"{}\"", fit(title, 100))
    }
}
impl Reason {
    fn text(&self) -> String {
        let place = if self.on_branch { " on a merged branch" } else { "" };
        format!("{}{place}: {}", &self.commit[..7], said(&self.title))
    }
}

fn often(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => times(n as i64),
    }
}
fn example(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!(", for example in {}", fit(&secret::plain(path), 80))
    }
}

/// The counted files of the main line never held it. Says what is known of it elsewhere, and "never" only when everything
/// was looked at. Gives the question that tells more.
fn nowhere(l: &List, dates: &[i64], word: &str, e: &Elsewhere, say: &mut Lines) -> &'static str {
    let day = |s: u32| date(dates[s as usize]);
    let there = e.outside.as_ref().is_some_and(|o| o.left.is_none());
    let mut lines = [vec![], vec![]];
    if let Some(b) = &e.branch {
        lines[1].push(match &b.open {
            Some(o) => {
                let still = if o.now > 0 { format!(", {} there now", times(o.now)) } else { String::new() };
                let name = fit(&secret::plain(&o.name), 60);
                format!("{word}: not in this history, only on {name}, which is not merged into it{still}.")
            }
            None if there => "Also tried on a side branch, and thrown away there.".to_string(),
            None => format!("{word}: only tried on a side branch, never in the counted files of the main line."),
        });
        let step = |s: &Step| format!("{} by {}: {}", date(s.date), &s.id.short()[..7], said(&secret::line(&s.title)));
        lines[1].push(format!("Came {}", step(&b.came)));
        lines[1].extend(match (&b.left, &b.open) {
            (Some(s), _) => Some(format!("Went {}", step(s))),
            (None, None) => Some("The merge did not bring it.".into()),
            (None, Some(_)) => None,
        });
    }
    if let Some(o) = &e.outside {
        let word = if e.branch.is_some() && !there { "On the main line" } else { word };
        let old = l.cut() && o.first == 0;
        let path = example(&o.path);
        lines[0].push(match o.left {
            None => {
                let from = if old { "older than this copy".into() } else { format!("since {}", day(o.first)) };
                format!("{word}: only in files that are not counted: {} now, {from}{path}.", times(o.now))
            }
            Some(left) => {
                let from =
                    if old { "It is older than this copy".into() } else { format!("Here from {}", day(o.first)) };
                format!("{word}: gone since {}. {from}, only in files that are not counted{path}.", day(left))
            }
        });
    }
    // What is there now comes first.
    if !there {
        lines.swap(0, 1);
    }
    lines.into_iter().flatten().for_each(|s| say.must(s));
    if e.branch.is_some() {
        return "--commits";
    }
    if e.outside.is_some() {
        return "--left-out";
    }
    let steps = count(l.steps() as i64, "change");
    if l.cut() {
        say.must(format!(
            "{word}: not in this copy, which holds only the newest {steps}. Older history was not looked at."
        ));
        return "";
    }
    if e.all() {
        let below = if l.only.is_empty() { "" } else { " below these paths" };
        let side = no_branch(l, e);
        say.must(format!("{word}: never here. Not in any text file{below} of any change{side}."));
        return "";
    }
    say.must(format!("{word}: not found in the counted files of the {steps} of the main line."));
    let mut open = vec![];
    if !e.branches_searched {
        open.push("all branches");
    }
    if !e.outside_searched {
        open.push("all files that are not counted");
    }
    say.must(format!("Could not be searched: {}.", open.join(", ")));
    if e.branches_searched {
        "--left-out"
    } else {
        "--commits"
    }
}

pub fn was(l: &List, a: &Args, p: &Progress, out: &mut String) -> Result<u8, Error> {
    let dates = l.dates();
    let mut known = false;
    let mut texts = vec![];
    let mut j = Json::default();
    let mut result = Ok(());
    j.object(|j| {
        answer::about(j, l);
        j.key("words").list(|j| {
            for w in &a.words {
                match one(l, a, &dates, w, p, j) {
                    Ok((k, text)) => {
                        known |= k;
                        texts.push(text);
                    }
                    Err(e) => {
                        result = Err(e);
                        return;
                    }
                }
            }
        });
    });
    result?;
    *out = if a.json { j.out } else { texts.join("\n\n") } + "\n";
    Ok(!known as u8)
}

/// Writes one word into the JSON, and gives whether something is known of it, and the text.
fn one(l: &List, a: &Args, dates: &[i64], asked: &str, p: &Progress, j: &mut Json) -> Result<(bool, String), Error> {
    let f = l.find(asked, a.how, p)?;
    let life = Life::of(&f.hits);
    let needle = Needle::like(asked, a.how);
    let e = beside(l, a, &f, p)?;
    let status = answer::status(l, &life, e.as_ref());
    let day = |s: u32| date(dates[s as usize]);
    // In a copy that was cut off nobody knows when such a word came.
    let older = |first: u32| l.cut() && first == 0;
    // More than one word, or signs between them.
    let piece = f.words.is_empty() && a.how == How::Exact;
    let word = {
        let w = fit(&secret::plain(&secret::word(asked)), 60);
        if piece {
            format!("\"{w}\"")
        } else {
            w
        }
    };
    let mut say = Lines::default();
    let mut why = None;
    let mut came = vec![];
    let mut still = Still::Nowhere;
    let mut next = "--why";
    let back = life.gone.iter().filter(|g| g.1.is_some()).count();
    match (life.first, life.left()) {
        (Some(first), Some(left)) => {
            let from =
                if older(first) { "It is older than this copy".into() } else { format!("Here from {}", day(first)) };
            say.must(format!("{word}: gone since {}. {from}, at most {}.", day(left), times(life.peak.1)));
            let r = reason(l, &needle, left)?;
            say.must(format!("Taken out by {}", r.text()));
            why = Some(r);
            if back > 0 {
                say.may(3, format!("Before that it left and came back {}.", often(back)));
            }
            still = l.still(&needle)?;
            match &still {
                Still::Nowhere => {}
                Still::Unknown => say.must(
                    "It may still stand in files that are not counted: they are too large to look into or not on this \
                     computer."
                        .into(),
                ),
                Still::There(n, path) => {
                    let much = n.map_or(String::new(), |n| format!(": {}", times(n)));
                    say.must(format!("It still stands in files that are not counted{much}{}.", example(path)));
                }
            }
            let lost = -f.hits.last().map_or(0, |h| h.1);
            came = l.successors(asked, left, lost, p)?;
        }
        (Some(first), None) => {
            let from = if older(first) { "older than this copy".into() } else { format!("since {}", day(first)) };
            let most = if life.peak.1 > life.now {
                format!(" Most: {} on {}.", times(life.peak.1), day(life.peak.0))
            } else {
                String::new()
            };
            say.must(format!("{word}: here now, {}, {from}.{most}", times(life.now)));
            // Somebody took it out once. Who adds more of it should know why.
            match life.gone.last() {
                Some(&(went, Some(again))) => {
                    let r = reason(l, &needle, went)?;
                    let n = if back == 1 {
                        "It was taken out once".into()
                    } else {
                        format!("It was taken out {}, last", often(back))
                    };
                    say.must(format!("{n} on {} by {}", day(went), r.text()));
                    let s = l.step(again as usize);
                    say.must(format!(
                        "Back since {} with {}: {}",
                        day(again),
                        &s.id.short()[..7],
                        said(&secret::line(&s.title))
                    ));
                }
                _ => next = "",
            }
        }
        _ => {
            next = nowhere(l, dates, &word, &e.clone().unwrap_or_default(), &mut say);
        }
    }
    if f.words.len() > 1 {
        let list: Vec<String> = f.words.iter().take(4).map(|w| fit(&secret::word(&w.0), 40)).collect();
        let more = if f.words.len() > 4 { format!(" and {} more", f.words.len() - 4) } else { String::new() };
        say.may(2, format!("Counted together: {}{more}.", list.join(", ")));
    }
    if !came.is_empty() {
        let list: Vec<String> =
            came.iter().map(|(w, n)| format!("{} ({})", fit(&secret::word(w), 40), times(*n))).collect();
        say.may(1, format!("New in the same change: {}.", list.join(", ")));
    }
    if life.first.is_none() && !piece {
        let near = l.near(asked, 3, p)?;
        if near.first().is_some_and(|w| apart(w) == apart(asked)) {
            say.must(format!("But here, written with other signs for the same letters: {}", fit(&near[0], 60)));
        } else if !near.is_empty() {
            say.may(
                2,
                format!("But here: {}", near.iter().map(|w| fit(&secret::word(w), 40)).collect::<Vec<_>>().join(", ")),
            );
        }
    }
    let list = |v: &[String]| fit(&secret::plain(&v.join(", ")), 60);
    if !a.only.is_empty() {
        say.must(format!("Only files below {} were counted.", list(&a.only)));
    }
    if !a.not.is_empty() {
        say.must(format!("Files below {} were left out on purpose.", list(&a.not)));
    }
    if l.repo.replaced > 0 || l.repo.grafts {
        say.may(3, "This project replaces parts of its history. The original history was counted.".into());
    }
    if !next.is_empty() {
        let word = if next == "--left-out" { "" } else { asked };
        // On a branch that is not merged only that branch can tell more.
        let open = e.as_ref().and_then(|e| e.branch.as_ref()?.open.as_ref()).filter(|_| next == "--commits");
        say.may(
            1,
            match open {
                Some(o) => format!("More: {}", again(&Args { tip: o.name.clone(), ..a.clone() }, asked, "--was")),
                None => format!("More: {}", again(a, word, next)),
            },
        );
    }
    let text = say.text();
    j.object(|j| {
        j.key("word").text(&secret::word(asked)).key("status").text(status).key("now").number(life.now);
        j.key("came");
        answer::step(j, l, life.first);
        j.key("gone");
        answer::step(j, l, life.left());
        for (key, value) in [("why", why.as_ref().map(|r| &r.title)), ("why_commit", why.as_ref().map(|r| &r.commit))] {
            j.key(key);
            match value {
                Some(v) => j.text(v),
                None => j.null(),
            };
        }
        j.key("came_back").number(back as i64);
        j.key("came_in_the_same_change").list(|j| {
            came.iter().for_each(|(w, _)| {
                j.text(&secret::word(w));
            })
        });
        answer::elsewhere(j, l, e.as_ref());
        j.key("still_in_uncounted_files");
        answer::still_in(j, &still);
        j.key("text").text(&text);
    });
    Ok((!["never", "not_found"].contains(&status), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_least_important_goes_first() {
        let mut l = Lines::default();
        l.must("a".repeat(300));
        l.may(2, "b".repeat(200));
        l.may(1, "c".repeat(200));
        l.must("d".into());
        assert_eq!(l.text(), format!("{}\n{}\nd", "a".repeat(300), "c".repeat(200)));
        // Signs that take no room on a screen are letters, too.
        let mut l = Lines::default();
        l.must("e\u{301}".repeat(2000));
        assert_eq!(l.text().chars().count(), MOST - 1);
    }
}
