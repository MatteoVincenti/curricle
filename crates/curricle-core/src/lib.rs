//! The part of Curricle that decides: which facts are supported, how a job matches, what happens next.
//!
//! Nothing here touches the disk, the network or the clock. Callers pass in the state, the texts and the time.

pub mod ats;
pub mod contacts;
pub mod dates;
pub mod document;
pub mod flow;
pub mod forget;
mod guard;
pub mod job;
pub mod jsonresume;
pub mod ledger;
pub mod model;
pub mod print;
pub mod report;
pub mod resume;
pub mod say;
pub mod score;
pub mod tasks;
#[cfg(test)]
mod testing;
pub mod view;
