//! The answers as JSON, for AI agents, build machines and pages. No answer has a field for the author of a change, and
//! the lines in which people sign (`Signed-off-by: ...`) are left out. The rest of a message is shown as it stands, so a
//! name that somebody wrote into it is shown, too.
//!
//! All days are `YYYY-MM-DD` in UTC. A step is `{"commit","date","title","merge"}`, or `null`.

use crate::ask::{Check, FileChange, Found, Kind, Life, New, Pace, Went, Why};
use crate::day;
use crate::json::Json;
use crate::list::List;
use crate::secret;
use crate::skip::REASONS;
use crate::story::{Elsewhere, Still};
use crate::walk::Step;

/// Every answer starts with this number. It grows when a field changes its meaning.
pub const FORM: i64 = 1;

pub fn step(j: &mut Json, l: &List, k: Option<u32>) {
    let Some(k) = k else {
        j.null();
        return;
    };
    let s = l.step(k as usize);
    j.object(|j| {
        j.key("commit").text(&s.id.hex(l.repo.kind));
        j.key("date").text(&day::text(s.date));
        j.key("title").text(&secret::line(&s.title));
        j.key("merge").yes(s.merge);
    });
}
/// Which state of which history was asked, and what was left out.
pub fn about(j: &mut Json, l: &List) {
    j.key("form").number(FORM);
    j.key("tip").text(&l.tip.hex(l.repo.kind));
    j.key("steps").number(l.steps() as i64);
    // Older steps are not on this computer: "first" only means "since the beginning of this copy".
    j.key("history_complete").yes(!l.cut());
    // `git replace` and grafts show another history. Here the original one is counted.
    j.key("replaced_objects").number(l.repo.replaced as i64).key("grafts").yes(l.repo.grafts);
    // Clocks that went wrong: these changes count as made now.
    j.key("steps_from_the_future").number(l.from_the_future() as i64);
    j.key("left_out").object(|j| {
        let left = l.left();
        for r in REASONS {
            let files: i32 = left.iter().filter(|x| x.reason == r).map(|x| x.now()).sum();
            let paths = left.iter().filter(|x| x.reason == r).count();
            if paths > 0 {
                j.key(r.key()).object(|j| {
                    j.key("files_now").number(files as i64).key("paths_ever").number(paths as i64);
                });
            }
        }
    });
}

/// What can be said about a word. "never" only when everything was looked at.
///
/// | | |
/// |---|---|
/// | `there`, `gone` | in the counted files of the main line |
/// | `only_on_branches` | it came and went on a merged branch: tried and thrown away. Or it is on a branch or version that is not merged: `on_branches.not_merged` names it |
/// | `only_in_uncounted` | it stands, or stood, only in files that are not counted. When it still does, this is said even if a branch had it, too |
/// | `never` | nowhere: not in this history, and on no other branch or version |
/// | `not_found` | not found, but not everything could be looked at |
pub fn status(l: &List, life: &Life, e: Option<&Elsewhere>) -> &'static str {
    match (life.first, life.left(), e) {
        (Some(_), None, _) => "there",
        (Some(_), Some(_), _) => "gone",
        (_, _, Some(e)) if e.outside.as_ref().is_some_and(|o| o.now > 0) => "only_in_uncounted",
        (_, _, Some(e)) if e.branch.is_some() => "only_on_branches",
        (_, _, Some(e)) if e.outside.is_some() => "only_in_uncounted",
        (_, _, Some(e)) if e.all() && !l.cut() => "never",
        _ => "not_found",
    }
}
fn commit(j: &mut Json, l: &List, s: &Step) {
    j.object(|j| {
        j.key("commit").text(&s.id.hex(l.repo.kind)).key("date").text(&day::text(s.date));
        j.key("title").text(&secret::line(&s.title));
    });
}
pub fn elsewhere(j: &mut Json, l: &List, e: Option<&Elsewhere>) {
    j.key("on_branches");
    match e.and_then(|e| e.branch.as_ref()) {
        None => j.null(),
        Some(b) => j.object(|j| {
            j.key("came");
            commit(j, l, &b.came);
            j.key("left");
            match &b.left {
                Some(s) => commit(j, l, s),
                None => {
                    j.null();
                }
            }
            j.key("not_merged");
            match &b.open {
                Some(o) => j.object(|j| {
                    j.key("name").text(&secret::plain(&o.name)).key("now").number(o.now);
                }),
                None => j.null(),
            };
        }),
    };
    j.key("in_uncounted");
    match e.and_then(|e| e.outside.as_ref()) {
        None => j.null(),
        Some(o) => j.object(|j| {
            j.key("first");
            step(j, l, Some(o.first));
            j.key("left");
            step(j, l, o.left);
            j.key("now").number(o.now).key("path").text(&secret::plain(&o.path));
        }),
    };
}
/// `null`: nowhere. A count of `null`: not everything could be read, so there is no number.
pub fn still_in(j: &mut Json, s: &Still) {
    match s {
        Still::Nowhere => j.null(),
        Still::Unknown => j.object(|j| {
            j.key("count").null().key("path").null();
        }),
        Still::There(n, path) => j.object(|j| {
            j.key("count");
            match n {
                Some(n) => j.number(*n),
                None => j.null(),
            };
            j.key("path").text(&secret::plain(path));
        }),
    };
}

/// `beside`: for each word that the main line does not know, what is known of it elsewhere.
pub fn curves(l: &List, dates: &[i64], found: &[Found], beside: &[Option<Elsewhere>], points: usize) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        let from = dates.first().copied().unwrap_or(0);
        let to = dates.last().copied().unwrap_or(0);
        j.key("points").list(|j| {
            for k in 1..=points as i64 {
                j.text(&day::text(from + ((to - from) as i128 * k as i128 / points as i128) as i64));
            }
        });
        j.key("words").list(|j| {
            for (f, e) in found.iter().zip(beside) {
                let life = Life::of(&f.hits);
                j.object(|j| {
                    j.key("word").text(&secret::word(&f.asked));
                    j.key("status").text(status(l, &life, e.as_ref()));
                    if life.first.is_none() {
                        elsewhere(j, l, e.as_ref());
                    }
                    j.key("now").number(life.now);
                    j.key("first");
                    step(j, l, life.first);
                    j.key("left");
                    step(j, l, life.left());
                    j.key("peak").object(|j| {
                        j.key("count").number(life.peak.1).key("step");
                        step(j, l, life.first.map(|_| life.peak.0));
                    });
                    j.key("changes").number(f.hits.len() as i64);
                    j.key("times_gone").number(life.gone.len() as i64);
                    if f.words.len() > 1 || f.words.first().is_some_and(|w| w.0 != f.asked) {
                        j.key("matched").list(|j| {
                            for (w, n) in f.words.iter().take(50) {
                                j.object(|j| {
                                    j.key("word").text(&secret::word(w)).key("now").number(*n);
                                });
                            }
                        });
                        j.key("matched_words").number(f.words.len() as i64);
                    }
                    j.key("curve").list(|j| {
                        for n in crate::ask::curve(dates, &f.hits, from, to, points) {
                            j.number(n);
                        }
                    });
                });
            }
        });
    });
    j.out
}

fn files(j: &mut Json, files: &[FileChange]) {
    // An agent does not want to read 500 files that all lost the same line.
    const SHOW: usize = 20;
    j.key("files_changed").number(files.len() as i64);
    j.key("files").list(|j| {
        for f in files.iter().take(SHOW) {
            j.object(|j| {
                j.key("path").text(&secret::plain(&f.path)).key("before").number(f.before).key("after").number(f.after);
                j.key("places").list(|j| {
                    for p in &f.places {
                        j.list(|j| {
                            for s in p {
                                j.object(|j| {
                                    j.key("line")
                                        .number(s.number as i64)
                                        .key("text")
                                        .text(&s.text)
                                        .key("hit")
                                        .yes(s.hit);
                                });
                            }
                        });
                    }
                });
                j.key("more_places").number(f.more as i64);
            });
        }
    });
}

/// Everything about one word: where it is, and the change that tells most about it.
pub struct Told<'a> {
    pub asked: &'a str,
    pub life: &'a Life,
    /// `None` when the word was never there.
    pub why: Option<&'a Why>,
    /// Words that came for the first time in the same change.
    pub came: &'a [(String, i64)],
    pub still: &'a Still,
    pub beside: Option<&'a Elsewhere>,
    /// Each time it went: the step, its message, the step with which it came back. The oldest first.
    pub gone_before: &'a [(u32, String, Option<u32>)],
}
pub fn why(l: &List, t: &Told) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        j.key("word").text(&secret::word(t.asked)).key("now").number(t.life.now);
        j.key("status").text(status(l, t.life, t.beside));
        elsewhere(j, l, t.beside);
        j.key("times_gone").number(t.life.gone.len() as i64);
        j.key("gone_before").list(|j| {
            for (went, message, back) in t.gone_before {
                j.object(|j| {
                    j.key("left");
                    step(j, l, Some(*went));
                    j.key("message").text(message).key("came_back");
                    step(j, l, *back);
                });
            }
        });
        // "gone" is said of the files that are counted. Here stands whether another one holds it.
        j.key("still_in_uncounted_files");
        still_in(j, t.still);
        j.key("change");
        match t.why {
            None => {
                j.null();
            }
            Some(w) => {
                j.object(|j| {
                    j.key("kind").text(match w.kind {
                        Kind::Came => "came",
                        Kind::Left => "left",
                        Kind::Moved => "moved",
                    });
                    j.key("step");
                    step(j, l, Some(w.step));
                    j.key("message").text(&w.message);
                    j.key("on_branch");
                    match &w.inside {
                        None => {
                            j.null();
                        }
                        Some((id, date, title)) => {
                            j.object(|j| {
                                j.key("commit").text(&id.hex(l.repo.kind)).key("date").text(&day::text(*date));
                                j.key("title").text(title);
                            });
                        }
                    }
                    files(j, &w.files);
                    // Likely names for the same thing. A hint, not a proof.
                    j.key("came_in_the_same_change").list(|j| {
                        for (word, n) in t.came {
                            j.object(|j| {
                                j.key("word").text(&secret::word(word)).key("count").number(*n);
                            });
                        }
                    });
                });
            }
        }
    });
    j.out
}

/// `now`: how often it is there at the end. Merges are not listed, so the changes together can make another number.
pub fn commits(l: &List, asked: &str, all: &[(Step, i64)], now: i64) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        j.key("word").text(&secret::word(asked)).key("now").number(now).key("commits").list(|j| {
            for (s, n) in all {
                j.object(|j| {
                    j.key("commit").text(&s.id.hex(l.repo.kind)).key("date").text(&day::text(s.date));
                    j.key("title").text(&secret::line(&s.title)).key("change").number(*n);
                });
            }
        });
    });
    j.out
}

/// `day`: the day from which on it was looked, when a time was given and not a version.
pub fn news(
    l: &List,
    (day, since): (Option<i64>, u32),
    new: &[New],
    gone: &[Went],
    notes: &[(&str, i64, i64)],
    most: usize,
) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        j.key("since_day");
        match day {
            Some(d) => j.text(&day::text(d)),
            None => j.null(),
        };
        j.key("since");
        step(j, l, ((since as usize) < l.steps()).then_some(since));
        j.key("notes").list(|j| {
            for (word, change, now) in notes {
                j.object(|j| {
                    j.key("word").text(word).key("change").number(*change).key("now").number(*now);
                });
            }
        });
        j.key("count").number(new.len() as i64);
        j.key("words").list(|j| {
            for n in new.iter().take(most) {
                j.object(|j| {
                    j.key("word").text(&secret::word(&n.word)).key("now").number(n.now);
                    j.key("files").number(n.files as i64).key("first");
                    step(j, l, Some(n.first));
                });
            }
        });
        j.key("gone_count").number(gone.len() as i64);
        j.key("gone").list(|j| {
            for n in gone.iter().take(most) {
                j.object(|j| {
                    j.key("word").text(&secret::word(&n.word)).key("before").number(n.before);
                    j.key("files").number(n.files as i64).key("left");
                    step(j, l, Some(n.left));
                });
            }
        });
    });
    j.out
}

pub fn pace(l: &List, old: &Found, new: Option<&Found>, p: &Pace) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        let now = |f: &Found| f.hits.iter().map(|h| h.1).sum::<i64>();
        j.key("old").object(|j| {
            j.key("word").text(&secret::word(&old.asked)).key("now").number(now(old));
        });
        if let Some(n) = new {
            j.key("new").object(|j| {
                j.key("word").text(&secret::word(&n.asked)).key("now").number(now(n));
            });
        }
        j.key("gone").yes(*p == Pace::Gone);
        if let Pace::Between { from, to, periods } = p {
            j.key("earliest").text(&day::text(*from)).key("latest").text(&day::text(*to));
            j.key("periods").list(|j| {
                for (days, lost) in periods {
                    j.object(|j| {
                        j.key("days").number(*days).key("fewer").number(*lost);
                    });
                }
            });
        } else {
            j.key("earliest").null().key("latest").null();
        }
        j.key("no_date_because");
        match p {
            Pace::No(why) => {
                j.text(why);
            }
            _ => {
                j.null();
            }
        }
    });
    j.out
}

pub fn check(l: &List, checks: &[Check]) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        j.key("ok").yes(checks.iter().all(Check::ok));
        j.key("words").list(|j| {
            for c in checks {
                j.object(|j| {
                    j.key("word").text(&secret::word(&c.asked)).key("ok").yes(c.ok());
                    j.key("now").number(c.now).key("allowed").number(c.allowed);
                    // More of it, not in `now`: for example in a folder with copies of other projects.
                    j.key("in_uncounted_files");
                    still_in(j, &c.uncounted);
                    // The base went on after this branch had left it: where that was, and the number there.
                    j.key("parted");
                    match &c.parted {
                        Some((id, n)) => j.object(|j| {
                            j.key("commit").text(&id.hex(l.repo.kind)).key("count").number(*n);
                        }),
                        None => j.null(),
                    };
                    files(j, &c.files);
                });
            }
        });
    });
    j.out
}

pub fn left_out(l: &List) -> String {
    let mut j = Json::default();
    j.object(|j| {
        about(j, l);
        j.key("files").list(|j| {
            for x in l.left() {
                j.object(|j| {
                    j.key("path").text(&secret::plain(&x.path)).key("reason").text(x.reason.key());
                    j.key("changes").number(x.hits.len() as i64).key("now").number(x.now() as i64);
                });
            }
        });
    });
    j.out
}
