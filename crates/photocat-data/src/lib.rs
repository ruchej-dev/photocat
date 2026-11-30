//! The data layer of photocat (ADR 0055): the SQLite database, the cache and the app trash.
//! It sits on `photocat-core` and knows nothing about decoding, a pass or the window.

pub mod db;
pub mod recycle;
pub mod storage;
