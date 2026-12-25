//! [BCF API 3.0](https://github.com/buildingSMART/BCF-API/tree/release_3_0): issues about a model.
//!
//! Identifiers are texts and not UUIDs, because existing servers use other formats and even an
//! example in the specification is not a valid UUID.

mod comment;
mod document;
mod event;
mod project;
mod topic;
mod viewpoint;

pub use comment::*;
pub use document::*;
pub use event::*;
pub use project::*;
pub use topic::*;
pub use viewpoint::*;
