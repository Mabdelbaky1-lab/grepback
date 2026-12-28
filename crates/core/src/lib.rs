//! Type any word and see its life in a project: when it came, how often it was used, when it left.
//!
//! The work goes through four modules:
//! 1. [`walk`]: which versions of files came and went with each step of the main line,
//! 2. [`count`]: the words of all these versions, counted through the differences that git has already stored,
//! 3. [`index`]: the list of all words with all their changes, on the disk,
//! 4. [`ask`]: the questions.
#![forbid(unsafe_code)]

pub mod answer;
pub mod ask;
pub mod count;
pub mod day;
pub mod deflate;
pub mod index;
pub mod json;
pub mod letters;
pub mod list;
pub mod pack;
pub mod page;
pub mod people;
pub mod same;
pub mod secret;
pub mod skip;
pub mod stay;
pub mod story;
pub mod walk;
pub mod words;

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// From the repository.
    Git(grepback_git::Error),
    /// From the repository or the list: these bytes cannot be right.
    Damaged(String),
    /// A version of this file is not on this computer, so no count would be right.
    Partial(String),
    /// The question makes no sense, or its answer is not in the list.
    Question(String),
    Io(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Git(e) => write!(f, "{e}"),
            Error::Damaged(s) => write!(f, "damaged: {s}"),
            Error::Partial(path) => write!(
                f,
                "this copy of the project is partial: some versions of files are still on the server (for example {path}), \
                 so a count would be wrong. Fetch them with `git fetch --refetch --no-filter`, \
                 or leave them out with `--without missing`"
            ),
            Error::Question(s) | Error::Io(s) => write!(f, "{s}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<grepback_git::Error> for Error {
    fn from(e: grepback_git::Error) -> Self {
        Error::Git(e)
    }
}

/// For a part of the plan that has a name and a form already, but no code.
pub fn not_yet<T>(what: &str) -> Result<T, Error> {
    Err(Error::Question(format!("{what} is not built yet")))
}

/// How far the work is, and how many threads may help. Somebody else can look at it while the work goes on.
pub struct Progress {
    pub threads: usize,
    stage: Mutex<&'static str>,
    done: AtomicUsize,
    all: AtomicUsize,
}
impl Default for Progress {
    fn default() -> Self {
        Progress::new(std::thread::available_parallelism().map_or(1, |n| n.get()))
    }
}
impl Progress {
    pub fn new(threads: usize) -> Progress {
        Progress {
            threads: threads.max(1),
            stage: Mutex::new("starting"),
            done: AtomicUsize::new(0),
            all: AtomicUsize::new(0),
        }
    }
    fn start(&self, stage: &'static str, all: usize) {
        self.done.store(0, Ordering::Relaxed);
        self.all.store(all, Ordering::Relaxed);
        *self.stage.lock().unwrap_or_else(|e| e.into_inner()) = stage;
    }
    /// What it does now, how much of it is done, how much there is.
    pub fn now(&self) -> (&'static str, usize, usize) {
        let stage = *self.stage.lock().unwrap_or_else(|e| e.into_inner());
        (stage, self.done.load(Ordering::Relaxed), self.all.load(Ordering::Relaxed))
    }
}

/// The parts of a work that several threads share.
struct Todo<'a> {
    next: AtomicUsize,
    parts: usize,
    stop: AtomicBool,
    p: &'a Progress,
}
impl Todo<'_> {
    fn next(&self) -> Option<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return None;
        }
        let k = self.next.fetch_add(1, Ordering::Relaxed);
        self.p.done.store(k.min(self.parts), Ordering::Relaxed);
        (k < self.parts).then_some(k)
    }
}
/// Runs `work` in all threads. Each one takes parts until none is left. The first error stops all.
fn each<T: Send>(p: &Progress, parts: usize, work: impl Fn(&Todo) -> Result<T, Error> + Sync) -> Result<Vec<T>, Error> {
    let todo = Todo { next: AtomicUsize::new(0), parts, stop: AtomicBool::new(false), p };
    let run = || {
        let r = work(&todo);
        if r.is_err() {
            todo.stop.store(true, Ordering::Relaxed);
        }
        r
    };
    // Also for one thread: folders inside folders need more room than the thread that called may have.
    let threads = p.threads.min(parts).max(1);
    std::thread::scope(|s| {
        let start = |_| std::thread::Builder::new().stack_size(32 << 20).spawn_scoped(s, run);
        let handles: Vec<_> = (0..threads).map(start).collect();
        handles
            .into_iter()
            .map(|h| match h.map(|h| h.join()) {
                Ok(Ok(r)) => r,
                Ok(Err(_)) => Err(Error::Io("a thread ended without a result".into())),
                Err(e) => Err(Error::Io(format!("cannot start a thread: {e}"))),
            })
            .collect()
    })
}
