//! The program for the terminal. All work is done in `grepback-core`; here it is only shown.
#![forbid(unsafe_code)]

mod args;
mod draw;
mod html;
mod was;

use args::{Args, HELP};
use draw::{count, fit, number, times, Paint};
use grepback_core::ask::{self, FileChange, Found, Hits, How, Kind, Life, Pace};
use grepback_core::index;
use grepback_core::list::{self, List, Wish};
use grepback_core::people::People;
use grepback_core::skip::{Skip, REASONS};
use grepback_core::story::{self, Elsewhere, Still, Tale};
use grepback_core::walk::Step;
use grepback_core::words::{apart, Needle};
use grepback_core::{answer, day, page, secret, Error, Progress};
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn main() -> ExitCode {
    let a = match args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("grepback: {}\nTry grepback --help", secret::plain(&e));
            return ExitCode::from(2);
        }
    };
    if a.version {
        println!("grepback {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if a.help || a.command.is_empty() && a.words.is_empty() {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let mut out = String::new();
    let code = match run(&a, &mut out) {
        Ok(c) => c,
        Err(e) => {
            // The text of an error can hold the name of a folder, a file or a branch.
            eprintln!("grepback: {}", secret::plain(&e.to_string()));
            if e.to_string().contains("no git repository") {
                eprintln!("Start it inside a project that uses git, or name one: grepback -C FOLDER WORD");
            }
            return ExitCode::from(2);
        }
    };
    // A reader that has seen enough (`| head`) is no mistake.
    let _ = std::io::stdout().write_all(out.as_bytes());
    ExitCode::from(code)
}

/// Opens the list. While it is made, one line shows how far it is, but only for a person.
fn open(a: &Args, p: &Progress) -> Result<List, Error> {
    let wish = Wish {
        tip: a.tip.clone(),
        skip: a.skip,
        only: a.only.clone(),
        not: a.not.clone(),
        prove: a.prove,
        fresh: a.fresh,
        place: a.place.clone(),
        way: None,
    };
    let dir = a.dir.as_deref().unwrap_or(Path::new("."));
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        if std::io::stderr().is_terminal() {
            s.spawn(|| {
                let mut shown = false;
                for k in 0.. {
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                    // Most lists are ready before anybody could read this.
                    if k > 15 {
                        let (stage, part, all) = p.now();
                        eprint!("\r\x1b[2K{stage} {}%", 100 * part / all.max(1));
                        shown = true;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if shown {
                    eprint!("\r\x1b[2K");
                }
            });
        }
        let l = List::open(dir, &wish, p);
        done.store(true, Ordering::Relaxed);
        l
    })
}

fn run(a: &Args, out: &mut String) -> Result<u8, Error> {
    let p = a.threads.map_or_else(Progress::default, Progress::new);
    let color = !a.no_color && !a.ascii && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
    let paint = Paint { color, ascii: a.ascii };
    let need = |n: std::ops::RangeInclusive<usize>, what: &str| {
        if n.contains(&a.words.len()) {
            Ok(())
        } else {
            Err(Error::Question(what.into()))
        }
    };
    // These two print the words as they are, also keys. Only the comparison with git asks for them.
    if ["counts", "hits"].contains(&a.command) && std::env::var_os("GREPBACK_PROOF").is_none() {
        return Err(Error::Question(format!("--proof-{} is only for proof/against_git.py", a.command)));
    }
    if a.command == "forget" {
        return forget(a, out);
    }
    let l = open(a, &p)?;
    let dates = l.dates();
    let find = |w: &String| l.find(w, a.how, &p);
    match a.command {
        "" => {
            let found = a.words.iter().map(find).collect::<Result<Vec<_>, _>>()?;
            if a.json {
                let beside = found.iter().map(|f| beside(&l, a, f, &p)).collect::<Result<Vec<_>, _>>()?;
                *out = answer::curves(&l, &dates, &found, &beside, a.points.unwrap_or(60)) + "\n";
            } else {
                need(1..=3, "a picture holds three words at most. --json takes more")?;
                life(&l, a, &dates, &found, &p, &paint, out)?;
            }
            // Like grep: 1 when nothing was found.
            Ok(found.iter().all(|f| f.hits.is_empty()) as u8)
        }
        "why" => {
            need(1..=1, "--why needs one word: grepback WORD --why")?;
            why(&l, a, &p, &paint, out)
        }
        "was" => {
            need(1..=20, "--was needs a word: grepback WORD --was")?;
            was::was(&l, a, &p, out)
        }
        "commits" => {
            need(1..=1, "--commits needs one word or piece of text: grepback WORD --commits")?;
            let all = l.commits(&Needle::like(&a.words[0], a.how), &p)?;
            if a.json {
                *out = answer::commits(&l, &a.words[0], &all) + "\n";
            } else {
                for (s, n) in &all {
                    let n = if *n > 0 { paint.good(&format!("{n:>+7}")) } else { paint.bad(&format!("{n:>+7}")) };
                    *out += &format!("{n}  {}\n", title(s));
                }
                *out += &paint.quiet(&format!("  {} on all merged branches\n", count(all.len() as i64, "commit")));
            }
            Ok(all.is_empty() as u8)
        }
        "to" => {
            need(1..=1, "--to needs one old and one new name: grepback OLD --to NEW")?;
            let new = a.to.clone().unwrap_or_default();
            let found = [find(&a.words[0])?, find(&new)?];
            if a.json {
                *out =
                    answer::pace(&l, &found[0], Some(&found[1]), &ask::pace(&dates, &found[0].hits, day::now())) + "\n";
            } else {
                finish(&l, a, &dates, &found, &p, &paint, out)?;
            }
            Ok(found[0].hits.is_empty() as u8)
        }
        "new" => {
            need(0..=0, "--new takes no word, only a time or a version: grepback --new 2w")?;
            news(&l, &dates, a, &p, &paint, out)
        }
        "check" => {
            need(1..=100, "--at-most and --base need a word: grepback OLD --at-most 0")?;
            let base = a.base.as_deref();
            let all = a.words.iter().map(|w| l.check(w, a.how, base, a.at_most, &p)).collect::<Result<Vec<_>, _>>()?;
            if a.json {
                *out = answer::check(&l, &all) + "\n";
            } else {
                for c in &all {
                    let word = secret::word(&c.asked);
                    let numbers = format!("{word}: {} now, {} allowed", number(c.now), number(c.allowed));
                    if c.ok() {
                        *out += &paint.good(&format!("ok    {numbers}\n"));
                    } else {
                        *out += &paint.bad(&format!("MORE  {numbers}\n"));
                        files(&c.files, &paint, out);
                    }
                    // "ok" is said of the files that are counted.
                    *out += &match &c.uncounted {
                        Still::Nowhere => String::new(),
                        Still::Unknown => "      Some files are not counted and could not be looked into.\n".into(),
                        Still::There(n, path) => {
                            let much = n.map_or("more of it".into(), |n| format!("{} more", times(n)));
                            let path = secret::plain(path);
                            draw::wrap(&format!("{much} in files that are not counted, for example in {path}."))
                        }
                    };
                }
            }
            Ok(!all.iter().all(|c| c.ok()) as u8)
        }
        "page" => page(&l, a, &p, out),
        "left" => {
            if a.json {
                *out = answer::left_out(&l) + "\n";
            } else {
                left(&l, &paint, out);
            }
            Ok(0)
        }
        "list" => {
            *out += &format!("{}\n", secret::plain(&l.folder.display().to_string()));
            *out += &format!(
                "{}, {} bytes, {}\n",
                count(l.steps() as i64, "change"),
                number(l.size() as i64),
                count(l.pieces.len() as i64, "file")
            );
            match l.made {
                None => *out += "It was up to date.\n",
                Some(m) => {
                    let ms = |d: Duration| format!("{:.0} ms", d.as_secs_f64() * 1e3);
                    let s = m.stages.map(ms);
                    *out += &format!(
                        "{} added in {}: finding them {}, comparing the folders {}, counting {}, writing {}\n",
                        count(m.steps as i64, "change"),
                        ms(m.time),
                        s[0],
                        s[1],
                        s[2],
                        s[3]
                    );
                    *out += &format!(
                        "{} versions of files ({} stored whole) with {} bytes; unpacked {} bytes; looked at {} words\n",
                        number(m.work.versions as i64),
                        number(m.work.whole as i64),
                        number(m.work.text as i64),
                        number(m.work.unpacked as i64),
                        number(m.work.words as i64)
                    );
                }
            }
            Ok(0)
        }
        "hits" => {
            // Not in the help: number of the step and change, for the proof against git.
            need(1..=1, "one word")?;
            find(&a.words[0])?.hits.iter().for_each(|h| *out += &format!("{} {}\n", h.0, h.1));
            Ok(0)
        }
        "counts" => {
            // Not in the help: all words with their numbers after each of the given steps. The proof against git reads it.
            for step in &a.words {
                let step: u32 = step.parse().map_err(|_| Error::Question("numbers of steps are needed".into()))?;
                if step as usize >= l.steps() {
                    return Err(Error::Question(format!("there is no step {step}")));
                }
                *out += &format!("step {step} {}\n", l.id(step as usize).hex(l.repo.kind));
                for (w, n) in l.counts(step, &p)? {
                    *out += &format!("{n} {w}\n");
                }
            }
            Ok(0)
        }
        _ => Err(Error::Question("unknown question".into())),
    }
}

fn title(s: &Step) -> String {
    format!("{}  {}  {}", day::text(s.date), &s.id.short()[..7], fit(&secret::line(&s.title), 48))
}
/// The name of the folder of the project.
fn project(l: &List) -> String {
    let folder = if l.repo.common.ends_with(".git") { l.repo.common.parent() } else { Some(l.repo.common.as_path()) };
    let name = folder.and_then(|f| f.file_name()).map_or("this project".into(), |n| n.to_string_lossy().into_owned());
    secret::plain(name.strip_suffix(".git").unwrap_or(&name))
}
/// The line above every picture.
fn head(l: &List, dates: &[i64], left: &str, paint: &Paint) -> String {
    let (a, b) = (dates[0], dates[dates.len() - 1]);
    let say = if b - a > 90 * day::DAY { draw::month } else { draw::date };
    let right = format!("{}, {} to {}", count(l.steps() as i64, "change"), say(a), say(b));
    let left = fit(left, draw::WIDE - 5 - right.len());
    let gap = " ".repeat(draw::WIDE - 3 - right.len() - draw::width(&left));
    format!("\n  {}{gap}{}\n\n", paint.strong(&left), paint.quiet(&right))
}
/// One word of a command, so that every shell takes it as it is.
fn typed(w: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_-./:,=@+".contains(c);
    if !w.is_empty() && w.chars().all(plain) {
        w.to_string()
    } else if !w.contains(['"', '$', '`', '\\', '!']) {
        format!("\"{w}\"")
    } else {
        format!("'{}'", w.replace('\'', "'\\''"))
    }
}
/// The next command: the same project, the same files and the same way to compare. Without them it would answer another
/// question. `word` can be empty.
fn again(a: &Args, word: &str, tail: &str) -> String {
    let mut c = vec!["grepback".to_string()];
    if let Some(d) = &a.dir {
        c.push(format!("-C {}", typed(&secret::plain(&d.display().to_string()))));
    }
    if !a.tip.is_empty() {
        c.push(format!("--tip {}", typed(&a.tip)));
    }
    c.extend(a.only.iter().map(|o| format!("--only {}", typed(o))));
    c.extend(a.not.iter().map(|o| format!("--not {}", typed(o))));
    let normal = Skip::default();
    let with: Vec<&str> = REASONS.iter().filter(|r| normal.has(**r) && !a.skip.has(**r)).map(|r| r.key()).collect();
    if !with.is_empty() {
        c.push(format!("--with {}", if a.skip == Skip(0) { "all".into() } else { with.join(",") }));
    }
    c.extend(REASONS.iter().filter(|r| !normal.has(**r) && a.skip.has(**r)).map(|r| format!("--without {}", r.key())));
    if !word.is_empty() {
        c.extend(match a.how {
            How::Exact => None,
            How::AnyCase => Some("-i".into()),
            How::Part => Some("-p".into()),
            How::Start => Some("-s".into()),
        });
    }
    let word = secret::word(word);
    if word.starts_with('-') {
        c.extend([tail.to_string(), "--".into(), typed(&word)]);
    } else {
        c.extend([if word.is_empty() { word } else { typed(&word) }, tail.to_string()]);
    }
    c.retain(|x| !x.is_empty());
    c.join(" ")
}

fn life(
    l: &List,
    a: &Args,
    dates: &[i64],
    found: &[Found],
    p: &Progress,
    paint: &Paint,
    out: &mut String,
) -> Result<(), Error> {
    let there: Vec<(String, &Hits)> =
        found.iter().filter(|f| !f.hits.is_empty()).map(|f| (secret::word(&f.asked), &f.hits)).collect();
    let name = project(l);
    if !there.is_empty() {
        *out += &head(l, dates, if there.len() == 1 { &there[0].0 } else { &name }, paint);
        *out += &draw::lives(l, dates, &there, paint);
    }
    *out += "\n";
    for f in found {
        let word = secret::word(&f.asked);
        if f.hits.is_empty() {
            never(l, a, f, &word, p, paint, out)?;
            continue;
        }
        if f.words.len() > 1 || f.words.first().is_some_and(|w| w.0 != f.asked) {
            let list: Vec<String> = f.words.iter().take(6).map(|w| secret::word(&w.0)).collect();
            let more = if f.words.len() > 6 { format!(" and {} more", f.words.len() - 6) } else { String::new() };
            *out += &draw::wrap(&format!("Counted together: {}{more}.", list.join(", ")));
        }
        *out += &draw::wrap(&draw::story(l, dates, &word, &f.hits));
        if Life::of(&f.hits).now == 0 {
            *out += &still(l, a, &f.asked)?;
        }
    }
    *out += "\n";
    if let [f] = found {
        if Life::of(&f.hits).left().is_some() {
            *out += &paint.quiet("  The last lines and the whole message: ");
            *out += &(again(a, &f.asked, "--why") + "\n");
        }
    }
    not_counted(l, a, paint, out);
    Ok(())
}
/// For a word that the main line does not know: what is known of it elsewhere.
fn beside(l: &List, a: &Args, f: &Found, p: &Progress) -> Result<Option<Elsewhere>, Error> {
    f.hits.is_empty().then(|| l.elsewhere(&Needle::like(&f.asked, a.how), p)).transpose()
}
/// The main line does not know this word. "Never" is said only when everything was looked at.
fn never(
    l: &List,
    a: &Args,
    f: &Found,
    word: &str,
    p: &Progress,
    paint: &Paint,
    out: &mut String,
) -> Result<(), Error> {
    let what = if f.words.is_empty() && a.how == How::Exact { "This text" } else { word };
    let steps = count(l.steps() as i64, "change");
    let e = beside(l, a, f, p)?.unwrap_or_default();
    let day = |s: &Step| draw::date(s.date);
    if let Some(b) = &e.branch {
        let went = match &b.left {
            Some(s) => format!("It came on {} and went on {}.", day(&b.came), day(s)),
            None => format!("It came there on {}, and the merge did not bring it.", day(&b.came)),
        };
        *out += &draw::wrap(&format!("{what} was never on the main line, but on a merged branch. {went}"));
        *out += "\n";
        for (say, s) in [("Came", Some(&b.came)), ("Went", b.left.as_ref())] {
            if let Some(s) = s {
                let sign = if say == "Came" { paint.good(say) } else { paint.bad(say) };
                *out += &format!("    {sign}  {}\n", title(s));
            }
        }
        *out += &format!("\n  {}{}\n", paint.quiet("All commits with it: "), again(a, &f.asked, "--commits"));
    }
    if let Some(o) = &e.outside {
        let dates = l.dates();
        let at = |s: u32| draw::date(dates[s as usize]);
        let path = secret::plain(&o.path);
        // In a copy that was cut off nobody knows when it came.
        let old = l.cut() && o.first == 0;
        let came = if old { "It is older than this copy".into() } else { format!("It came on {}", at(o.first)) };
        *out += &draw::wrap(&match o.left {
            None => format!(
                "{what} stands only in files that are not counted: {} now, for example in {path}. {came}.",
                times(o.now)
            ),
            Some(left) => format!(
                "{what} is not here. It stood only in files that are not counted, for example in {path}. {came} and went on {}.",
                at(left)
            ),
        });
    }
    if e.branch.is_none() && e.outside.is_none() {
        let mut open = vec![];
        if !e.branches_searched {
            open.push(format!(
                "Merged branches have too many commits to search them now: {}",
                again(a, &f.asked, "--commits")
            ));
        }
        if !e.outside_searched {
            open.push("The files that are not counted could not all be searched.".into());
        }
        let below = if l.only.is_empty() { "" } else { " below these paths" };
        *out += &draw::wrap(&if l.cut() {
            format!("{what} is not in this copy, which holds only the newest {steps}.")
        } else if open.is_empty() {
            let side = if (0..l.steps()).any(|k| l.step(k).merge) { ", and on no merged branch" } else { "" };
            format!("{what} was never here. Not in any text file{below} of any change{side}.")
        } else {
            format!("{what} was not found in the counted files of the {steps} of the main line.")
        });
        open.iter().for_each(|o| *out += &draw::wrap(o));
    }
    let near = if f.words.is_empty() && a.how == How::Exact { vec![] } else { l.near(&f.asked, 5, p)? };
    if near.first().is_some_and(|w| apart(w) == apart(&f.asked)) {
        *out += &draw::wrap(&format!(
            "But here, written with other signs for the same letters: {}. Copy it from this line.",
            near.join("  ")
        ));
    } else if !near.is_empty() {
        *out += &format!("  {} {}\n", paint.quiet("But here:"), near.join("  "));
    }
    Ok(())
}
/// "Gone" is said of the files that are counted. When the word stands in another one, that is said, too.
fn still(l: &List, a: &Args, asked: &str) -> Result<String, Error> {
    Ok(match l.still(&Needle::like(asked, a.how))? {
        Still::Nowhere => String::new(),
        Still::There(n, path) => {
            let much = n.map_or(String::new(), |n| format!(": {}", times(n)));
            let path = secret::plain(&path);
            draw::wrap(&format!("It still stands in files that are not counted{much}, for example in {path}."))
        }
        Still::Unknown => draw::wrap(
            "Some files are not counted, and they are too large to look into or not on this computer. It may still \
             stand there.",
        ),
    })
}
/// Every picture ends with what is not in it.
fn not_counted(l: &List, a: &Args, paint: &Paint, out: &mut String) {
    let n = l.left().iter().filter(|x| x.now() > 0).map(|x| x.now() as i64).sum::<i64>();
    if n > 0 {
        *out += &paint.quiet(&format!("  Not counted: {}. Which and why: ", count(n, "file")));
        *out += &(again(a, "", "--left-out") + "\n");
    }
    if !l.only.is_empty() {
        *out += &paint.quiet(&format!("  Only files below {} were counted.\n", secret::plain(&l.only.join(", "))));
    }
    if l.cut() {
        *out += &paint.quiet("  This copy does not hold the older history. Fetch it: ");
        let dir = a
            .dir
            .as_ref()
            .map_or(String::new(), |d| format!("-C {} ", typed(&secret::plain(&d.display().to_string()))));
        *out += &format!("git {dir}fetch --unshallow\n");
    }
    if l.repo.replaced > 0 {
        *out += &paint.quiet("  This repository replaces some objects (git replace). The originals are counted.\n");
    }
    if l.repo.grafts {
        *out += &paint.quiet("  This repository has grafts (.git/info/grafts). They are not followed.\n");
    }
    let late = l.from_the_future();
    if late > 0 {
        *out += &paint.quiet(&format!(
            "  {} at the end with a day that has not come yet: a clock was wrong. Shown as today.\n",
            count(late as i64, "change")
        ));
    }
    out.push('\n');
}

/// The old name against the new one.
fn finish(
    l: &List,
    a: &Args,
    dates: &[i64],
    f: &[Found; 2],
    p: &Progress,
    paint: &Paint,
    out: &mut String,
) -> Result<(), Error> {
    let args = a;
    let [old, new] = f;
    if old.hits.is_empty() || new.hits.is_empty() {
        return life(l, args, dates, f, p, paint, out);
    }
    let (a, b) = (secret::word(&old.asked), secret::word(&new.asked));
    let words = [(a.clone(), &old.hits), (b.clone(), &new.hits)];
    *out += &head(l, dates, &project(l), paint);
    *out += &draw::lives(l, dates, &words, paint);
    *out += "\n";
    let (x, y) = (Life::of(&old.hits), Life::of(&new.hits));
    let last = dates[dates.len() - 1];
    let today = day::now().max(last);
    let mut text = match ask::pace(dates, &old.hits, today) {
        Pace::Gone => {
            let left = x.left().map_or(last, |s| dates[s as usize]);
            let more = still(l, args, &old.asked)?.replace("\n ", "").trim().to_string();
            format!("{a} is gone since {}. {more}", draw::date(left))
        }
        Pace::Between { from, to, .. } => {
            let mut s = format!(
                "{} left of {}. If it goes on as in the last 12 months, the last one goes between {} and {}. The two \
                 dates come from the slowest and the fastest of the last four quarters. It is a calculation, not a promise.",
                number(x.now), number(x.peak.1), draw::month(from), draw::month(to)
            );
            if let Pace::Between { from, to, .. } = ask::pace_on(dates, &old.hits, today - 4 * ask::QUARTER) {
                s += &format!(
                    " One year earlier the same rule said: between {} and {}.",
                    draw::month(from),
                    draw::month(to)
                );
            }
            s
        }
        Pace::No(_) => {
            // The lowest point since its height.
            let (mut now, mut low) = (0, (x.peak.0, x.peak.1));
            for h in &old.hits {
                now += h.1;
                if h.0 >= x.peak.0 && now <= low.1 {
                    low = (h.0, now);
                }
            }
            let before = ask::number_on(dates, &old.hits, today - 4 * ask::QUARTER);
            let left = format!("{} left of {}. No date:", number(x.now), number(x.peak.1));
            if today - last > ask::QUARTER {
                format!("{left} nothing has changed in this project since {}.", draw::date(last))
            } else if x.now > low.1 {
                let since = draw::date(dates[low.0 as usize]);
                format!(
                    "{left} it is becoming more. Since {since} {a} went from {} to {}.",
                    number(low.1),
                    number(x.now)
                )
            } else if before > x.now {
                format!(
                    "{left} it does not get less steadily enough. In the last 12 months {a} went from {} to {}.",
                    number(before),
                    number(x.now)
                )
            } else {
                let moved = old.hits.last().map_or(last, |h| dates[h.0 as usize]);
                format!("{left} none of them has gone since {}.", draw::date(moved))
            }
        }
    };
    text += &format!(" {b} is here {}.", times(y.now));
    *out += &draw::wrap(&text);
    *out += "\n";
    *out += &paint.quiet(if x.now > 0 {
        "  To keep it from growing, in a build: "
    } else {
        "  To keep it away, in a build: "
    });
    // The check judges each file as it is today, so its number can be higher than that of the picture.
    let now = l.now_alone(&Needle::like(&old.asked, args.how), x.now)?;
    *out += &(again(args, &old.asked, &format!("--at-most {now}")) + "\n");
    not_counted(l, args, paint, out);
    Ok(())
}

fn files(list: &[FileChange], paint: &Paint, out: &mut String) {
    const SHOW: usize = 3;
    for f in list.iter().take(SHOW) {
        *out += &format!(
            "\n  {}  {}\n",
            paint.strong(&secret::plain(&f.path)),
            paint.quiet(&format!("{} to {}", f.before, f.after))
        );
        for (k, place) in f.places.iter().take(2).enumerate() {
            if k > 0 {
                *out += &paint.quiet("       ...\n");
            }
            for s in place {
                let sign = if s.hit { '>' } else { ' ' };
                let line =
                    format!("  {sign}{:>5}  {}", s.number, fit(&s.text, draw::WIDE - 11)).trim_end().to_string() + "\n";
                *out += &if !s.hit {
                    paint.quiet(&line)
                } else if f.after < f.before {
                    paint.bad(&line)
                } else {
                    paint.good(&line)
                };
            }
        }
        let more = f.more + f.places.len().saturating_sub(2);
        if more > 0 {
            *out += &paint.quiet(&format!("         and {}\n", count(more as i64, "more place")));
        }
    }
    if list.len() > SHOW {
        *out += &paint.quiet(&format!("\n  and {}\n", count((list.len() - SHOW) as i64, "more file")));
    }
}

fn why(l: &List, a: &Args, p: &Progress, paint: &Paint, out: &mut String) -> Result<u8, Error> {
    let f = l.find(&a.words[0], a.how, p)?;
    let life = Life::of(&f.hits);
    // The change to tell about: the one that was asked for, the last one that took the word out, or the one that brought
    // it. A word that is there again was thrown out once; the reason for that is what somebody wants to know.
    let went = life.gone.last().copied();
    let step = match &a.at {
        Some(rev) => {
            let id = l.repo.resolve(rev)?;
            let k = (0..l.steps()).find(|&k| l.id(k) == id);
            Some(k.ok_or(Error::Question(format!("{rev} is not on the main line of this branch")))? as u32)
        }
        None if a.came => life.first,
        None => went.map(|g| g.0).or(life.first),
    };
    let needle = Needle::like(&f.asked, a.how);
    let why = match step.filter(|_| life.first.is_some()) {
        None => None,
        Some(s) => {
            let kind = match f.hits.iter().find(|h| h.0 == s).map_or(0, |h| h.1.signum()) {
                1 => Kind::Came,
                -1 => Kind::Left,
                _ => Kind::Moved,
            };
            Some(l.why(s, &needle, kind)?)
        }
    };
    let came = match &why {
        Some(w) if w.kind == Kind::Left => {
            let lost = -f.hits.iter().find(|h| h.0 == w.step).map_or(0, |h| h.1);
            l.successors(&a.words[0], w.step, lost, p)?
        }
        _ => vec![],
    };
    if a.json {
        const SHOW: usize = 20;
        let still = if life.now == 0 && life.first.is_some() { l.still(&needle)? } else { Still::Nowhere };
        let old = &life.gone[life.gone.len().saturating_sub(SHOW)..];
        let gone = old.iter().map(|g| Ok((g.0, l.message(g.0)?, g.1))).collect::<Result<Vec<_>, Error>>()?;
        *out = answer::why(
            l,
            &answer::Told {
                asked: &a.words[0],
                life: &life,
                why: why.as_ref(),
                came: &came,
                still: &still,
                beside: beside(l, a, &f, p)?.as_ref(),
                gone_before: &gone,
            },
        ) + "\n";
        return Ok(why.is_none() as u8);
    }
    let word = secret::word(&a.words[0]);
    let Some(w) = why else {
        out.push('\n');
        never(l, a, &f, &word, p, paint, out)?;
        out.push('\n');
        not_counted(l, a, paint, out);
        return Ok(1);
    };
    let dates = l.dates();
    out.push('\n');
    *out += &draw::wrap(&draw::story(l, &dates, &word, &f.hits));
    if life.now == 0 {
        *out += &still(l, a, &f.asked)?;
    }
    let s = l.step(w.step as usize);
    let what = match (w.kind, a.at.is_some()) {
        (_, true) => paint.strong("In change"),
        (Kind::Left, _) => paint.bad(&match life.gone.len() {
            _ if life.now == 0 => "Gone with".to_string(),
            1 => "Taken out once, with".into(),
            n => format!("Taken out {n} times, the last time with"),
        }),
        _ => paint.good("Came with"),
    };
    let by = if w.author.is_empty() { String::new() } else { paint.quiet(&format!(", by {}", w.author)) };
    *out += &format!("\n  {what} {}, {}{by}\n", &s.id.short()[..7], draw::date(s.date));
    let lines: Vec<&str> = w.message.lines().collect();
    for (k, m) in lines.iter().take(16).enumerate() {
        let m = fit(m, draw::WIDE - 5);
        *out += format!("    {}", if k == 0 { paint.strong(&m) } else { m }).trim_end();
        out.push('\n');
    }
    if lines.len() > 16 {
        *out += &paint.quiet(&format!("    and {} more\n", count(lines.len() as i64 - 16, "line")));
    }
    if let Some((id, date, title)) = &w.inside {
        *out += &format!(
            "\n  That was the merge of a branch. On the branch it was\n    {}  {}  {}\n",
            &id.short()[..7],
            draw::date(*date),
            fit(title, 52)
        );
    }
    if w.kind == Kind::Moved {
        *out += if w.files.is_empty() {
            "\n  This change did not touch it.\n"
        } else {
            "\n  The number did not change: this change moved it between files.\n"
        };
    }
    files(&w.files, paint, out);
    if w.files.is_empty() && w.kind != Kind::Moved {
        *out += "\n  This change moved it between files, or changed only files that are not counted.\n";
    }
    if let (None, Some((gone, Some(back)))) = (&a.at, went.filter(|g| g.0 == w.step)) {
        let _ = gone;
        let s = l.step(back as usize);
        *out += &format!("\n  {} {}, {}\n", paint.good("Came back with"), &s.id.short()[..7], draw::date(s.date));
        *out += &format!("    {}\n", paint.strong(&fit(&secret::line(&s.title), draw::WIDE - 5)));
        *out += &format!("\n  {}{}\n", paint.quiet("How it came the first time: "), again(a, &f.asked, "--came"));
    }
    if !came.is_empty() {
        let list: Vec<String> = came.iter().map(|(w, n)| format!("{} ({})", secret::word(w), times(*n))).collect();
        out.push('\n');
        *out += &draw::wrap(&format!("New in the same change: {}.", list.join(", ")));
        *out += &paint.quiet("  Both in one picture: ");
        *out += &(again(a, &f.asked, &format!("--to {}", typed(&secret::word(&came[0].0)))) + "\n");
    }
    out.push('\n');
    not_counted(l, a, paint, out);
    Ok(0)
}

/// `7 days before the newest change`
fn ago(what: &str) -> String {
    let n: i64 = what[..what.len() - 1].parse().unwrap_or(0);
    let unit = match what.as_bytes()[what.len() - 1] {
        b'd' => "day",
        b'w' => "week",
        b'm' => "month",
        _ => "year",
    };
    format!("{} before the newest change", count(n, unit))
}

fn news(l: &List, dates: &[i64], a: &Args, p: &Progress, paint: &Paint, out: &mut String) -> Result<u8, Error> {
    let what = a.since.as_deref().unwrap_or("7d");
    let since = l.since(what, dates)?;
    let given = ask::since_day(what, dates);
    // Which day that was. In a project that sleeps "the last week" lies years ago.
    let from = match given {
        Some((d, true)) => format!("{}, {}", draw::date(d), ago(what)),
        Some((d, false)) => draw::date(d),
        None => format!("{what} ({})", draw::date(dates[since.saturating_sub(1) as usize])),
    };
    let mut new = l.new_words(since, p)?;
    let mut gone = l.gone_words(since, p)?;
    let notes = l.notes(since)?;
    // In how many files each word stands (or stood). Words of data and tests are not worth a line.
    let mut all = a.all;
    let mut people = People::of(&l.repo, l.tip)?;
    if (since as usize) < l.steps() {
        let last = l.steps() as u32 - 1;
        let old = since.saturating_sub(1);
        match (story::files_of(l, &[last], &mut people)?, story::files_of(l, &[old], &mut people)?) {
            (Some(now), Some(before)) => {
                new.iter_mut().for_each(|n| n.files = now.get(n.word.as_bytes()).copied().unwrap_or(0));
                gone.iter_mut().for_each(|n| n.files = before.get(n.word.as_bytes()).copied().unwrap_or(0));
            }
            // Too large to look into every file: then the number of places must do.
            _ => all = true,
        }
    }
    let before = new.len();
    new.retain(|n| n.now > 5 || !people.hidden.contains(&n.word));
    gone.retain(|n| n.before > 5 || !people.hidden.contains(&n.word));
    let hidden = before - new.len();
    if !a.all {
        new.retain(|n| !people.parts.contains(&n.word));
        gone.retain(|n| !people.parts.contains(&n.word));
        new.retain(|n| story::is_name(&n.word) && (all || n.files > 0));
        gone.retain(|n| story::is_name(&n.word) && (all || n.files > 0));
    }
    new.sort_by(|a, b| (b.files, b.now, &a.word).cmp(&(a.files, a.now, &b.word)));
    gone.sort_by(|a, b| (b.files, b.before, &a.word).cmp(&(a.files, a.before, &b.word)));
    if a.json {
        *out = answer::news(l, (given.map(|g| g.0), since), &new, &gone, &notes, a.most.unwrap_or(1000)) + "\n";
        return Ok(0);
    }
    *out += &head(l, dates, &project(l), paint);
    if since as usize >= l.steps() {
        *out += &draw::wrap(&format!(
            "No change since {from}. The newest one is of {}.",
            draw::date(dates[dates.len() - 1])
        ));
        out.push('\n');
        return Ok(0);
    }
    *out += &draw::wrap(&format!("Since {from}: {}.", count(l.steps() as i64 - since as i64, "change")));
    out.push('\n');
    let most = a.most.unwrap_or(24);
    let new: Vec<(String, i64)> = new.into_iter().map(|n| (n.word, n.now)).collect();
    let gone: Vec<(String, i64)> = gone.into_iter().map(|n| (n.word, n.before)).collect();
    for (say, list) in [("Here for the first time", new), ("Gone", gone)] {
        *out += &format!("  {}: {}\n\n", paint.strong(say), count(list.len() as i64, "word"));
        let show = &list[..most.min(list.len())];
        let high = show.len().div_ceil(3);
        for k in 0..high {
            let one =
                |(w, n): &(String, i64)| format!("  {}{:>5}", draw::pad(&fit(&secret::word(w), 17), 18), number(*n));
            let line: Vec<String> = (0..3).filter_map(|c| show.get(k + c * high)).map(one).collect();
            *out += line.join("").trim_end();
            out.push('\n');
        }
        if list.len() > show.len() {
            *out += &paint.quiet(&format!(
                "\n  and {} more: --most {}\n",
                number((list.len() - show.len()) as i64),
                list.len()
            ));
        }
        if !list.is_empty() {
            out.push('\n');
        }
    }
    let list: Vec<String> =
        notes.iter().filter(|n| n.1 != 0).map(|(w, d, now)| format!("{w} {d:+} (now {})", number(*now))).collect();
    if !list.is_empty() {
        *out += &format!("  Notes for later: {}\n\n", list.join(", "));
    }
    if hidden > 0 {
        *out +=
            &paint.quiet(&format!("  Not listed because they look like passwords: {}\n", count(hidden as i64, "word")));
    }
    if !a.all {
        *out += &paint.quiet("  Words only in data and tests, numbers and names of authors are not listed: --all\n\n");
    }
    Ok(0)
}

fn left(l: &List, paint: &Paint, out: &mut String) {
    let left = l.left();
    if left.is_empty() {
        *out += "\n  Every file was counted.\n";
    }
    for r in REASONS {
        let mine: Vec<_> = left.iter().filter(|x| x.reason == r).collect();
        if mine.is_empty() {
            continue;
        }
        let switch = match r.key() {
            "missing" => "fetch them first".into(),
            "asked" => "without --not".into(),
            key => format!("--with {key}"),
        };
        *out += &format!("\n  {}  {}\n", paint.strong(r.text()), paint.quiet(&format!("count them: {switch}")));
        for x in mine {
            let state = match x.now() {
                0 => "gone".into(),
                1 if !x.path.ends_with('/') => "there".into(),
                n => format!("{} files", number(n as i64)),
            };
            *out += &format!("    {}  {state}\n", draw::pad(&fit(&secret::plain(&x.path), 62), 62));
        }
    }
    *out += &paint.quiet("\n  Words of more than 100 bytes are never counted.\n\n");
}

/// One file that anybody can open. With the ending `.page` only the packed data, for a page on the web.
fn page(l: &List, a: &Args, p: &Progress, out: &mut String) -> Result<u8, Error> {
    let Some(file) = &a.out else { return Err(Error::Question("--page needs the name of a file".into())) };
    let shown = secret::plain(&file.display().to_string());
    // A page must never overwrite something else by a slip of the hand.
    let end = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    // `--page DIR/`: many files for the web.
    let parts = file.as_os_str().to_string_lossy().ends_with(['/', std::path::MAIN_SEPARATOR]);
    if !parts && !["html", "htm", "page"].contains(&end.as_str()) {
        return Err(Error::Question(format!("{shown} is no name for a page. It must end with .html")));
    }
    if !parts && std::fs::symlink_metadata(file).is_ok_and(|m| !m.is_file()) {
        return Err(Error::Question(format!("{shown} is a link or a folder. Take another name")));
    }
    if let Ok(old) = std::fs::read(file) {
        let start = String::from_utf8_lossy(&old[..old.len().min(4000)]).into_owned();
        if !old.is_empty() && !start.contains(" - Grepback</title>") && !old.starts_with(b"grepback page ") {
            return Err(Error::Question(format!(
                "{shown} is there already and was not made by grepback. Take another name"
            )));
        }
    }
    if a.words.len() > 3 {
        return Err(Error::Question("a page starts with three words at most".into()));
    }
    let name = project(l);
    let link =
        a.link.clone().or_else(|| a.url.as_ref().map(|u| format!("{}/commit/{{commit}}", u.trim_end_matches('/'))));
    for u in [&a.url, &link].into_iter().flatten() {
        if !u.starts_with("https://") && !u.starts_with("http://") {
            return Err(Error::Question(format!("{u} is no address that starts with https://")));
        }
    }
    let tales = a.tales.as_ref().map_or(Ok(vec![]), |f| tales(f))?;
    let most = a.most.unwrap_or(24_000_000);
    let o = page::Options {
        name: a.title.clone().unwrap_or(name),
        url: a.url.clone(),
        link,
        start: a.words.clone(),
        tales,
        public: a.public,
        licence: a.licence.clone(),
        most,
    };
    if parts {
        // To do (C): write these files into the folder. PLAN.md, chapter 5, says into which one.
        let _files = [page::make_parts(l, &o, p)?, html::web(&o)?].concat();
        return grepback_core::not_yet("--page FOLDER/");
    }
    let data = page::make(l, &o, p)?;
    let whole = if end == "page" { data } else { html::page(&o.name, &data) };
    // First under a new name beside it, so that nobody ever sees half a page.
    let half = file.with_file_name(format!(".{}.half", list::new_name()));
    let io = |e: std::io::Error| Error::Io(format!("{shown}: {e}"));
    let done = index::new_file(&half)?.write_all(&whole).and_then(|()| std::fs::rename(&half, file));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&half);
        return Err(io(e));
    }
    *out += &format!("{shown} ({:.1} MB). Open it in any browser.\n", whole.len() as f64 / 1e6);
    Ok(0)
}
/// A line for each picture: words with spaces between them, a tab, the sentence in English, a tab, the one in Arabic.
fn tales(file: &Path) -> Result<Vec<Tale>, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| Error::Io(format!("{}: {e}", file.display())))?;
    let one = |(k, l): (usize, &str)| {
        let part: Vec<&str> = l.split('\t').collect();
        match part[..] {
            [w, en, ar] if !w.trim().is_empty() => Ok(Tale {
                words: w.split_whitespace().map(str::to_string).collect(),
                key: String::new(),
                own: Some((en.trim().into(), ar.trim().into())),
            }),
            _ => Err(Error::Question(format!("{}, line {}: words, tab, English, tab, Arabic", file.display(), k + 1))),
        }
    };
    text.lines().enumerate().filter(|x| !x.1.trim().is_empty()).map(one).collect()
}

fn forget(a: &Args, out: &mut String) -> Result<u8, Error> {
    let folder = list::folder(a.dir.as_deref().unwrap_or(Path::new(".")), a.place.as_deref())?;
    let n = list::delete(&folder)?;
    *out += &format!("{} deleted in {}\n", count(n as i64, "file"), secret::plain(&folder.display().to_string()));
    Ok(0)
}
