//! One ONNX session on the threads the budget gave (M30.2).
//!
//! `ort` has two pools: intra-op (inside one inference) and inter-op (between independent nodes).
//! The intra-op pool is the pass's threads, because a pass already spreads files over them and a
//! single inference is where the work is; the inter-op pool is one, since a second level would
//! multiply the thread count past what the machine gave. Both numbers come from here, the only
//! place a session is built, so a new model cannot spend threads the budget did not hand out.

use anyhow::Result;
use ort::environment::Environment;
use ort::session::Session;
use std::path::Path;

fn oe<R>(e: ort::Error<R>) -> anyhow::Error {
    anyhow::anyhow!("model: {e}")
}

pub fn session(env: &Environment, path: &Path, threads: usize) -> Result<Session> {
    Session::builder(env)
        .map_err(oe)?
        .with_intra_threads(threads.max(1))
        .map_err(oe)?
        .with_inter_threads(1)
        .map_err(oe)?
        .commit_from_file(path)
        .map_err(oe)
}
