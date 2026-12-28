//! One rule for files that have to be left out because of what stands in them: a file is left out for its **whole stay**,
//! from the change that brings it to the change that takes it away.
//!
//! Without this rule a data file that grows over the limit for one month would look like the death of thousands of words,
//! and their return a month later. The counts would be right, and the story wrong.

use crate::count::{count, Counted, Task};
use crate::skip::{in_order, Left, Reason};
use crate::walk::{Event, Walked};
use crate::{Error, Progress};
use grepback_git::Store;
use std::collections::{HashMap, HashSet};

/// Is this reason one that only the content can tell?
pub fn by_content(r: Reason) -> bool {
    matches!(r, Reason::Minified | Reason::Binary | Reason::Large)
}
/// Can a list be cut off after `keep` steps? Not when a file is left out there only because of what came later.
pub fn can_be_cut(left: &[Left], keep: usize) -> bool {
    let split = |h: &&(u32, i32)| (h.0 as usize) < keep;
    let open = |l: &&Left| l.hits.iter().filter(split).map(|h| h.1).sum::<i32>() > 0;
    !left.iter().filter(|l| by_content(l.reason)).filter(open).any(|l| l.hits.iter().any(|h| h.0 as usize >= keep))
}

/// Counts, and takes out again what was counted of files that had to be left out at another time of the same stay.
/// `open`: files that were left out when this piece of the history began.
/// The second answer: older pieces of the list counted such a file. They have to be made again.
pub fn count_stays(
    store: &Store,
    mut walked: Walked,
    open: &HashMap<String, Reason>,
    task: Task,
    p: &Progress,
) -> Result<(Counted, bool), Error> {
    let mut forced: Vec<Left> = vec![];
    if !open.is_empty() {
        let numbers: HashMap<u32, Reason> =
            walked.paths.iter().enumerate().filter_map(|(k, x)| Some((k as u32, *open.get(x)?))).collect();
        let mut mine: HashMap<u32, Vec<Event>> = HashMap::new();
        walked
            .events
            .iter()
            .filter(|e| numbers.contains_key(&e.path))
            .for_each(|e| mine.entry(e.path).or_default().push(*e));
        // Until which step does the stay go on?
        let mut ends: HashMap<u32, u32> = HashMap::new();
        for (path, events) in mine {
            let (stay, _) = stays(events).swap_remove(0);
            ends.insert(path, stay.last().map_or(0, |e| e.step));
            let hits = stay.iter().map(|e| (e.step, e.n)).collect();
            forced.push(Left { path: walked.paths[path as usize].clone(), reason: numbers[&path], hits });
        }
        // At the last step of a stay the file only goes; if it came again there, the stay would go on.
        walked.events.retain(|e| ends.get(&e.path).is_none_or(|end| e.step > *end));
    }
    let mut c = count(store, walked, task, p)?;
    let mut again = false;
    if !c.touched.is_empty() {
        let mut mine: HashMap<u32, Vec<Event>> = HashMap::new();
        c.touched.iter().for_each(|e| mine.entry(e.path).or_default().push(*e));
        let mut back: Vec<Event> = vec![];
        let mut left: Vec<Left> = vec![];
        for (path, events) in mine {
            let name = &c.paths[path as usize];
            for (stay, before) in stays(events) {
                let Some(reason) = stay.iter().find_map(|e| c.reasons.get(&e.blob).copied()) else { continue };
                again |= before;
                back.extend(stay.iter().filter(|e| !c.reasons.contains_key(&e.blob)).map(|e| Event { n: -e.n, ..*e }));
                left.push(Left { path: name.clone(), reason, hits: stay.iter().map(|e| (e.step, e.n)).collect() });
            }
        }
        let names: HashSet<&str> = left.iter().map(|l| l.path.as_str()).collect();
        c.left.retain(|l| !by_content(l.reason) || !names.contains(l.path.as_str()));
        c.left.extend(left);
        if !back.is_empty() && !again {
            let paths = std::mem::take(&mut c.paths);
            let second = count(store, Walked { events: back, paths, left: vec![] }, task, p)?;
            c.parts.extend(second.parts);
        }
    }
    c.left.extend(forced);
    c.left = in_order(std::mem::take(&mut c.left));
    Ok((c, again))
}

/// Cuts the events of one file into its stays. `true`: it was there before the first event.
fn stays(mut events: Vec<Event>) -> Vec<(Vec<Event>, bool)> {
    events.sort_unstable_by_key(|e| (e.step, e.n));
    let mut now = events.first().is_some_and(|e| e.n < 0) as i32;
    let mut out = vec![(vec![], now > 0)];
    for of_step in events.chunk_by(|a, b| a.step == b.step) {
        if now == 0 && out.last().is_some_and(|s| !s.0.is_empty()) {
            out.push((vec![], false));
        }
        now += of_step.iter().map(|e| e.n).sum::<i32>();
        if let Some(s) = out.last_mut() {
            s.0.extend_from_slice(of_step);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use grepback_git::Place;
    #[test]
    fn a_stay_ends_when_the_file_goes() {
        let e = |step, n| Event { blob: Place::Loose(0), step, n, path: 0 };
        let cut = |v: &[(u32, i32)]| -> Vec<(usize, bool)> {
            stays(v.iter().map(|x| e(x.0, x.1)).collect()).into_iter().map(|s| (s.0.len(), s.1)).collect()
        };
        assert_eq!(cut(&[(1, 1), (2, -1), (2, 1), (5, -1), (7, 1)]), [(4, false), (1, false)]);
        assert_eq!(cut(&[(2, -1), (2, 1), (5, -1)]), [(3, true)]);
        assert_eq!(cut(&[(2, -1), (3, 1)]), [(1, true), (1, false)]);
    }
}
