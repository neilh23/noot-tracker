//! The piano. It has two versions, each in a folder of its own: `design/MODULE_VERSIONS.md`
//! says how the versions of a module are kept. Version 2 is the piano. Version 1 is there
//! to try the versions out.

pub mod v1;
pub mod v2;
pub use v2::*;
