//! `dc`: the reference implementation of Director's Comments.

pub mod anchor;
pub mod delegate;
pub mod doc;
pub mod lang;
pub mod lint;
pub mod registry;
pub mod resolve;
pub mod scan;
pub mod show;
pub mod sidecar;
pub mod util;

/// The version of the file format this build implements.
pub const FORMAT_VERSION: u32 = 1;
