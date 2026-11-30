//! The engine of photocat (ADR 0055): indexing, duplicates, the date arrangement and the copy
//! check. It sits on `photocat-core` and `photocat-data` and knows nothing about the window.

pub mod dupes;
pub mod index;
pub mod organize;
pub mod verify;
