//! `grepback WORD [WORD ...] --was`: one short answer for a person in a hurry, and for an agent that is about to add
//! something. Is it here, was it here, since when is it gone, why, what came in the same change, was it only tried on a
//! side branch. It never says more than was looked at.
//!
//! The form is fixed (PLAN.md, chapter 4):
//! - Text: at most [`MOST`] letters for each word, the command to read on included.
//! - JSON: what [`grepback_core::answer::about`] writes, then `words`, one object for each word:
//!   `word`, `status` ([`grepback_core::answer::status`]), `now`, `came` (step), `gone` (step, `null` while it is here),
//!   `why` (first line of the message of that change, `null` while it is here), `came_back` (how often),
//!   `came_in_the_same_change` (at most 3 words), `on_branches`, `in_uncounted`, `still_in_uncounted_files`,
//!   `text` (the same answer as without `--json`).
//! - It ends with 0 when something is known of at least one word, else with 1.

use crate::args::Args;
use grepback_core::list::List;
use grepback_core::{not_yet, Error, Progress};

/// Letters of one answer.
#[allow(dead_code)]
pub const MOST: usize = 600;

pub fn was(_l: &List, _a: &Args, _p: &Progress, _out: &mut String) -> Result<u8, Error> {
    not_yet("--was")
}
