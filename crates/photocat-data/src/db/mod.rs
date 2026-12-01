//! SQLite: the schema, inserts, reads, statistics.
//!
//! The module is split by subject (M27.3): `schema` is the only place the DDL lives, and a query
//! is found by the table it serves. `mod.rs` holds the module list and the re-exports only, so a
//! caller still writes `db::load_all` and never learns the folder.

mod albums;
mod faces;
mod files;
mod human;
mod media;
mod progress;
mod run_mark;
pub mod runs;
mod schema;
mod settings;
mod space;
mod tables;
mod tags;
mod vectors;

#[cfg(test)]
mod tests;

pub use albums::*;
pub use faces::*;
pub use files::*;
pub use human::*;
pub use media::*;
pub use progress::*;
pub use run_mark::*;
pub use schema::*;
pub use settings::*;
pub use space::*;
pub use tables::*;
pub use tags::*;
pub use vectors::*;
