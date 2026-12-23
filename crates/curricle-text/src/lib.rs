//! Text handling shared by every other crate: character hygiene, sentences, numbers, wording levels.
//!
//! Nothing here performs I/O or knows about resumes as a domain. Every function is deterministic.

pub mod chars;
pub mod denial;
pub mod lang;
pub mod lint;
pub mod normalize;
pub mod numbers;
pub mod plain;
pub mod sentence;
pub mod stems;
pub mod style;
pub mod terms;
pub mod wording;

pub use lang::Lang;
