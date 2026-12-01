//! The bottom layer of photocat (ADR 0055): hashing, EXIF, previews, the external programs and
//! the interface language and the one spelling of a path. Nothing here knows about the database, the window or a background pass.

pub mod atomic;
pub mod derive;
pub mod flags;
pub mod i18n;
pub mod media;
pub mod open;
pub mod path;
pub mod sysinfo;
pub mod tools;
pub mod update;
pub mod version;
