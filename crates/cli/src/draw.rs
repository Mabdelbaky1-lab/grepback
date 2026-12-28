//! The life of a word as a picture made of letters. The newest time is on top, as in `git log`.

use grepback_core::ask::{Hits, Life};
use grepback_core::day::{self, DAY};
use grepback_core::list::List;
use grepback_core::secret;

/// Nothing is wider than this.
pub const WIDE: usize = 80;

pub struct Paint {
    pub color: bool,
    pub ascii: bool,
}
impl Paint {
    fn with(&self, code: &str, s: &str) -> String {
        if self.color && !s.trim().is_empty() {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    pub fn strong(&self, s: &str) -> String {
        self.with("1", s)
    }
    pub fn quiet(&self, s: &str) -> String {
        self.with("2", s)
    }
    pub fn good(&self, s: &str) -> String {
        self.with("1;32", s)
    }
    pub fn bad(&self, s: &str) -> String {
        self.with("1;31", s)
    }
    /// The color of the shape with this number.
    fn shape(&self, k: usize, s: &str) -> String {
        self.with(["35", "36", "33"][k % 3], s)
    }
}

/// `12,345`
pub fn number(n: i64) -> String {
    let d = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in d.chars().enumerate() {
        if k > 0 && (d.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}
pub fn count(n: i64, one: &str) -> String {
    format!("{} {one}{}", number(n), if n == 1 { "" } else { "s" })
}
pub fn times(n: i64) -> String {
    count(n, "time")
}

/// So many columns does a terminal need for a text without colors.
pub fn width(s: &str) -> usize {
    s.chars()
        .map(|c| match c as u32 {
            0x0300..=0x036F | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x200B..=0x200F | 0xFE00..=0xFE0F => 0,
            0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F => 2,
            0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD => 2,
            _ => 1,
        })
        .sum()
}
/// Cuts a text that needs more columns.
pub fn fit(s: &str, most: usize) -> String {
    if width(s) <= most {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        if width(&out) + width(c.encode_utf8(&mut [0; 4])) + 3 > most {
            break;
        }
        out.push(c);
    }
    out.trim_end().to_string() + "..."
}
pub fn pad(s: &str, to: usize) -> String {
    format!("{s}{}", " ".repeat(to.saturating_sub(width(s))))
}
/// Breaks a text into lines, two columns from the edge.
pub fn wrap(s: &str) -> String {
    let mut out = String::new();
    let mut line = String::from(" ");
    for w in s.split(' ').filter(|w| !w.is_empty()) {
        if width(&line) + 1 + width(w) > WIDE - 1 && line.len() > 1 {
            out += &line;
            out.push('\n');
            line = " ".into();
        }
        line.push(' ');
        line += w;
    }
    out + &line + "\n"
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// `3 May 2026`
pub fn date(s: i64) -> String {
    let (y, m, d) = day::civil(s);
    format!("{d} {} {y}", MONTHS[m as usize - 1])
}
pub fn month(s: i64) -> String {
    let (y, m, _) = day::civil(s);
    format!("{} {y}", MONTHS[m as usize - 1])
}
/// `15 years and 9 months`
pub fn lasted(from: i64, to: i64) -> String {
    let ((a, b, c), (y, m, d)) = (day::civil(from), day::civil(to));
    let months = (y - a) * 12 + m as i64 - b as i64 - (d < c) as i64;
    if months < 1 {
        let days = (to - from) / DAY;
        return if days < 1 { "less than a day".into() } else { count(days, "day") };
    }
    match (months / 12, months % 12) {
        (0, m) => count(m, "month"),
        (y, 0) => count(y, "year"),
        (y, m) => format!("{} and {}", count(y, "year"), count(m, "month")),
    }
}

struct Row {
    name: String,
    from: i64,
    to: i64,
}
/// The parts of time, one for each line, the newest first: years, months, days or hours.
fn rows(from: i64, to: i64) -> Vec<Row> {
    const MOST: i64 = 20;
    let step =
        |n: i64| [1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30, 50, 100].into_iter().find(|s| n / s < MOST).unwrap_or(500);
    let mut out = vec![];
    let (a, b) = (day::civil(from), day::civil(to));
    if to - from > 3 * 365 * DAY {
        let s = step(b.0 - a.0 + 1);
        let mut y = a.0 - a.0.rem_euclid(s);
        while y <= b.0 {
            let (first, last) = (y.max(a.0), (y + s - 1).min(b.0));
            let name = if first == last { first.to_string() } else { format!("{first}-{:02}", last.rem_euclid(100)) };
            out.push(Row { name, from: day::seconds(y, 1, 1), to: day::seconds(y + s, 1, 1) });
            y += s;
        }
    } else if to - from > 75 * DAY {
        let (first, last) = (a.0 * 12 + a.1 as i64 - 1, b.0 * 12 + b.1 as i64 - 1);
        let s = step(last - first + 1);
        let start = |m: i64| day::seconds(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1);
        let mut m = first - first % s;
        while m <= last {
            out.push(Row { name: month(start(m.max(first))), from: start(m), to: start(m + s) });
            m += s;
        }
    } else {
        let part = if to - from > 4 * DAY {
            DAY
        } else if to - from > 19 * 3600 {
            6 * 3600
        } else {
            3600
        };
        let first = from.div_euclid(part);
        let s = step(to.div_euclid(part) - first + 1);
        let mut k = first;
        while k * part <= to {
            let t = k * part;
            let (_, m, d) = day::civil(t);
            let mut name = format!("{d:>2} {}", MONTHS[m as usize - 1]);
            if part < DAY {
                name += &format!(" {:02}:00", t.rem_euclid(DAY) / 3600);
            }
            out.push(Row { name, from: t, to: t + s * part });
            k += s;
        }
    }
    out.reverse();
    out
}
/// The number at the end of a time. When that is 0, but the word was there in between: its highest number in that time.
fn height(dates: &[i64], hits: &Hits, r: &Row) -> i64 {
    let (mut now, mut most) = (0, 0);
    for h in hits {
        let t = dates[h.0 as usize];
        if t >= r.to {
            break;
        }
        if t >= r.from {
            most = most.max(now).max(now + h.1);
        }
        now += h.1;
    }
    if now > 0 {
        now
    } else {
        most
    }
}

/// One line of the shape, the same to both sides, `2 * half` columns wide.
fn bar(n: i64, peak: i64, half: usize, k: usize, p: &Paint) -> String {
    if n <= 0 {
        return " ".repeat(2 * half);
    }
    // In half columns, and never nothing: "one is left" must not look like "gone".
    let mut size = ((n as f64 / peak as f64 * (half * 2) as f64).round() as usize).clamp(1, half * 2);
    let line = if p.ascii {
        size += size % 2;
        "#".repeat(size)
    } else {
        let full = "█".repeat(size / 2 * 2);
        if size % 2 == 1 {
            format!("▐{full}▌")
        } else {
            full
        }
    };
    let room = " ".repeat(half - size.div_ceil(2));
    format!("{room}{}{room}", p.shape(k, &line))
}

/// What is worth a note: the first and the last change always, then going and coming back, then large jumps.
fn notes(hits: &Hits, most: usize) -> Vec<(u32, i64, i64)> {
    let mut now = 0;
    let all: Vec<(u32, i64, i64)> = hits
        .iter()
        .map(|h| {
            let was = now;
            now += h.1;
            (h.0, was, now)
        })
        .collect();
    let peak = all.iter().map(|x| x.2).max().unwrap_or(0);
    let last = all.len() - 1;
    let must = |k: usize| k == 0 || k == last && all[k].2 == 0;
    let mut rest: Vec<usize> = (0..all.len())
        .filter(|&k| {
            let (_, was, n) = all[k];
            !must(k) && (was == 0 || n == 0 || (n - was).abs() >= 3.max(peak * 12 / 100))
        })
        .collect();
    rest.sort_by_key(|&k| (all[k].1 != 0 && all[k].2 != 0, -(all[k].2 - all[k].1).abs()));
    let mut out: Vec<usize> = (0..all.len()).filter(|&k| must(k)).collect();
    rest.truncate(most.saturating_sub(out.len()));
    out.extend(rest);
    out.sort_unstable_by(|a, b| b.cmp(a));
    out.into_iter().map(|k| all[k]).collect()
}

/// One to three words, each with its shape. All have the same scale. One word has notes beside it.
pub fn lives(l: &List, dates: &[i64], words: &[(String, &Hits)], p: &Paint) -> String {
    let rows = rows(dates[0], dates[dates.len() - 1]);
    let label = rows.iter().map(|r| r.name.len()).max().unwrap_or(4);
    let half = [14, 14, 9][words.len().min(3) - 1];
    let peak = words.iter().map(|w| Life::of(w.1).peak.1).max().unwrap_or(1).max(1);
    // A word that was there three times shall not look like one that filled the project.
    let size = half.min(peak as usize);
    let edge = " ".repeat(half - size);
    let mut side: Vec<String> = vec![String::new(); rows.len()];
    let room = WIDE - (2 + label + 1 + 2 * half + 2) - 1;
    if let [(_, hits)] = words {
        let mut free = 0;
        for (step, was, now) in notes(hits, 5) {
            let t = dates[step as usize];
            let at = rows.iter().position(|r| (r.from..r.to).contains(&t)).unwrap_or(0).max(free);
            let old = step == 0 && l.cut();
            let head = match (was, now) {
                _ if step == hits[0].0 && old => p.strong("Already here"),
                _ if step == hits[0].0 => p.good("Came"),
                (0, _) => p.good("Came back"),
                (_, 0) => p.bad("Gone"),
                (a, b) if b > a => p.strong(&format!("{} more", number(b - a))),
                (a, b) => p.strong(&format!("{} fewer", number(a - b))),
            };
            let day = if old { String::new() } else { format!(" {}", date(t)) };
            let from = if was == 0 { String::new() } else { format!(", {} to {}", number(was), number(now)) };
            let s = l.step(step as usize);
            let title = fit(&secret::line(&s.title), room - 8);
            side.resize(side.len().max(at + 2), String::new());
            side[at] = format!("{head}{day}{from}");
            side[at + 1] = format!("{} {title}", p.quiet(&s.id.short()[..7]));
            free = at + 2;
        }
    }
    let mut out = String::new();
    if words.len() > 1 {
        out += &" ".repeat(2 + label + 1);
        for (k, (w, _)) in words.iter().enumerate() {
            let w = fit(w, 2 * half);
            let before = (2 * half - width(&w)) / 2;
            out += &" ".repeat(before);
            out += &p.shape(k, &w);
            out += &" ".repeat(2 * half - width(&w) - before + 2);
        }
        out = out.trim_end().to_string() + "\n";
    }
    for (k, note) in side.iter().enumerate() {
        let mut line = match rows.get(k) {
            Some(r) => {
                let bars = words
                    .iter()
                    .enumerate()
                    .map(|(i, w)| format!("{edge}{}{edge}", bar(height(dates, w.1, r), peak, size, i, p)));
                format!("  {} {}", p.quiet(&pad(&r.name, label)), bars.collect::<Vec<_>>().join("  "))
            }
            None => " ".repeat(3 + label + 2 * half),
        };
        if !note.is_empty() {
            line += "  ";
            line += note;
        }
        out += line.trim_end();
        out.push('\n');
    }
    out
}

/// The life in one or two sentences.
pub fn story(l: &List, dates: &[i64], word: &str, hits: &Hits) -> String {
    let life = Life::of(hits);
    let Some(first) = life.first else { return format!("{word} was never here.") };
    let day = |s: u32| date(dates[s as usize]);
    let mut out;
    if l.cut() && first == 0 {
        // Nobody can know from this copy when such a word came.
        return match life.left() {
            Some(s) => format!("{word} is older than this copy. The last one went on {}.", day(s)),
            None => format!("{word} is older than this copy. In the newest change it is here {}.", times(life.now)),
        };
    }
    if let Some(left) = life.left() {
        let lost = -hits.last().map_or(0, |h| h.1);
        let lived = lasted(dates[first as usize], dates[left as usize]);
        out = format!("{word} was here for {lived}, at most {}. ", times(life.peak.1));
        out += &if lost > 9 || lost > 1 && lost == life.peak.1 {
            format!("On {} one change took out every one of them.", day(left))
        } else {
            format!("The last one went on {}.", day(left))
        };
    } else {
        out = format!("{word} came on {}. In the newest change it is here {}.", day(first), times(life.now));
        if life.peak.1 > life.now {
            out += &format!(" It was here most often on {}: {}.", day(life.peak.0), times(life.peak.1));
        }
    }
    let back = life.gone.iter().filter(|g| g.1.is_some()).count();
    if back > 0 {
        let n = match back {
            1 => "once".to_string(),
            2 => "twice".to_string(),
            n => times(n as i64),
        };
        out += &format!(" In between it left and came back {n}.");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Paint = Paint { color: false, ascii: false };
    #[test]
    fn shapes() {
        assert_eq!(bar(10, 10, 4, 0, &P), "████████");
        assert_eq!(bar(1, 1000, 4, 0, &P), "   ▐▌   ");
        assert_eq!(bar(5, 10, 4, 0, &P), "  ████  ");
        assert_eq!(bar(0, 10, 4, 0, &P), "        ");
        for n in 0..=300 {
            assert_eq!(width(&bar(n, 300, 14, 0, &P)), 28, "{n}");
            assert_eq!(width(&bar(n, 300, 14, 0, &Paint { ascii: true, ..P })), 28, "{n}");
        }
    }
    #[test]
    fn times_fit_on_a_screen() {
        for days in [0, 1, 2, 3, 5, 20, 74, 76, 200, 700, 1000, 1100, 3000, 9000, 14_000, 40_000] {
            let to = 1_790_000_000;
            let from = to - days * DAY;
            let r = rows(from, to);
            assert!((1..=21).contains(&r.len()), "{days} days: {} rows", r.len());
            assert!(r[r.len() - 1].from <= from && r[0].to > to, "{days}");
            assert!(r.windows(2).all(|w| w[0].from == w[1].to), "{days}");
        }
    }
    #[test]
    fn lengths() {
        let d = |y, m, d| day::seconds(y, m, d);
        assert_eq!(lasted(d(2010, 7, 23), d(2026, 5, 3)), "15 years and 9 months");
        assert_eq!(lasted(d(2020, 1, 31), d(2020, 2, 28)), "28 days");
        assert_eq!(lasted(d(2020, 1, 1), d(2021, 1, 1)), "1 year");
        assert_eq!(lasted(5, 6), "less than a day");
        assert_eq!((width("أبٌ"), width("漢字"), width("abc")), (2, 4, 3));
        assert_eq!(fit("漢字漢字", 7), "漢字...");
        assert!(wrap(&"word ".repeat(60)).lines().all(|l| width(l) < WIDE));
    }
}
