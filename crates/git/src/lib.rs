//! Reads a git repository without the program `git`. It only ever opens files for reading.
//!
//! Written from git's own documentation of its files (`gitformat-pack`, `gitformat-index`, `gitrepository-layout`),
//! not from git's source.
//!
//! What makes this reader different from others: it does not hide how git stored an object. [`pack::Pack::entry`]
//! says "this is a difference to that object over there", because the word counter wants exactly that.
#![forbid(unsafe_code)]

pub mod check;
pub mod delta;
pub mod hash;
pub mod inflate;
pub mod object;
pub mod pack;
pub mod refs;
pub mod store;

pub use hash::{Oid, OidKind};
pub use object::{Commit, Kind};
pub use store::{Place, Store};

use std::fmt;

/// Everything that can go wrong while reading. Each message is made for a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The bytes on the disk cannot be right.
    Damaged(String),
    /// An object that another object names is not on this computer.
    Missing(Oid, OidKind),
    /// A valid repository that uses something this reader does not know.
    Unsupported(String),
    /// Nothing with this name.
    NotFound(String),
    /// The operating system said no.
    Io(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Damaged(s) => write!(f, "damaged: {s}"),
            Error::Missing(id, kind) => write!(f, "object {} is not on this computer", id.hex(*kind)),
            Error::Unsupported(s) => write!(f, "not supported: {s}"),
            Error::NotFound(s) => write!(f, "not found: {s}"),
            Error::Io(s) => write!(f, "{s}"),
        }
    }
}
impl std::error::Error for Error {}

pub(crate) fn damaged<T>(what: impl Into<String>) -> Result<T> {
    Err(Error::Damaged(what.into()))
}
pub(crate) fn io(path: &std::path::Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::Io(format!("{}: {e}", path.display()))
}
