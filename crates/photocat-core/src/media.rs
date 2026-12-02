//! How fast a folder can be read (M32.3, ADR 0062): one short measured read of the medium a pass is
//! about to walk, and the number of readers that fits it.
//!
//! The plan asked the operating system what the medium is (`/sys/block/<dev>/queue/rotational`,
//! `GetDriveTypeW`, `statfs`). A measured read answers the better question — how fast *this* folder
//! reads *right now* — with one code path on every system: a USB SSD is not a spinning disk, a
//! network share may be cached to death, and the page cache makes yesterday's slow disk fast.
//!
//! The probe only reads (the archive invariant of AGENTS.md §1) and never takes more than
//! [`SAMPLE_BYTES`] or [`LIMIT`], so a dead share costs a pass two seconds, not a minute.
//!
//! Since M40.1 there are two readings: [`probe`] streams a sample of one file, [`probe_random`]
//! reads a chunk from the middle of several. The first is the number a copy of the archive gives,
//! the second is the number a pass lives with — a photo or a video is opened and seeked, and a
//! disk that streams at 100 MiB/s can answer a scattered read ten times slower.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The bytes one probe reads at most: enough to tell a page cache from a disk, small enough that a
/// network share answers inside the limit.
pub const SAMPLE_BYTES: u64 = 16 << 20;

/// The time one probe may take. A folder that cannot deliver the sample in this window is slow by
/// definition, and the pass must not wait for the rest.
pub const LIMIT: Duration = Duration::from_secs(2);

/// How many files a probe reads before it gives up on finding the sample: a folder of one big video
/// and a folder of a thousand photos must both answer.
const FILES: usize = 8;

/// The bytes a scattered probe reads from one file (M40.1): one real request of the medium, small
/// enough that a slow disk answers at once.
pub const RANDOM_CHUNK: u64 = 64 << 10;

/// The bytes a scattered probe reads in total, and the files it opens at most: a dozen scattered
/// reads are enough to tell a page cache from a spinning disk, and the cost stays under a second.
pub const RANDOM_BYTES: u64 = 4 << 20;
const RANDOM_FILES: usize = 12;

/// What one probe measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub bytes: u64,
    pub seconds: f64,
}

impl Reading {
    /// The bytes a second the folder answered with.
    pub fn bps(&self) -> f64 {
        if self.seconds <= 0.0 {
            return 0.0;
        }
        self.bytes as f64 / self.seconds
    }

    /// The medium as a class: what the readers are chosen by.
    pub fn medium(&self) -> Medium {
        Medium::of(self.bps())
    }
}

/// The classes a measured read falls into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Medium {
    /// A page cache, an NVMe or a fast SSD: 500 MB/s and up. The budget's threads read at once.
    Fast,
    /// A spinning disk or a fast link: 100–500 MB/s. A quarter of the threads, two at least.
    Medium,
    /// A slow disk or a link with a round trip: below 100 MB/s. Two readers, because more of them
    /// only add seeks and waits.
    Slow,
}

impl Medium {
    pub fn of(bps: f64) -> Medium {
        if bps >= 500e6 {
            Medium::Fast
        } else if bps >= 100e6 {
            Medium::Medium
        } else {
            Medium::Slow
        }
    }

    /// The readers a pass gives this medium out of the budget's `threads`.
    pub fn readers(self, threads: usize) -> usize {
        let threads = threads.max(1);
        match self {
            Medium::Fast => threads,
            Medium::Medium => (threads / 4).max(2).min(threads),
            Medium::Slow => 2.min(threads),
        }
    }
}

/// Read a sample from the folder, in one of its files or a few of them, and answer how fast it came.
///
/// Nothing is written and nothing is kept: the bytes are dropped as they arrive. `None` — the
/// folder has no readable file, which the pass itself will report.
pub fn probe(dir: &Path) -> Option<Reading> {
    let started = Instant::now();
    let mut bytes = 0u64;
    let mut buf = vec![0u8; 1 << 20];
    let mut files = 0usize;
    for path in files_of(dir, 0, &mut Vec::new()) {
        if files >= FILES || bytes >= SAMPLE_BYTES || started.elapsed() >= LIMIT {
            break;
        }
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        files += 1;
        while bytes < SAMPLE_BYTES && started.elapsed() < LIMIT {
            match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => bytes += n as u64,
                Err(_) => break,
            }
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    (bytes > 0).then_some(Reading { bytes, seconds })
}

/// Read a chunk from the middle of several files: how the medium answers when the reads are
/// scattered (M40.1).
///
/// The number [`probe`] gives answers “how fast does this folder stream”, which is the right
/// question for a copy and the wrong one for an index run: every photo and every video is a fresh
/// open, and on a spinning disk, a fragmented volume or a share with a round trip the answer is a
/// different number by an order of magnitude. This probe asks that second question, with the same
/// bounds as the first — reads only, no write, no temporary file, and never more than
/// [`RANDOM_BYTES`] or [`LIMIT`].
///
/// A chunk is taken from the middle of a file rather than from its head: the head of a large video
/// is exactly what the page cache already holds after the first probe.
pub fn probe_random(dir: &Path) -> Option<Reading> {
    let started = Instant::now();
    let mut bytes = 0u64;
    let mut buf = vec![0u8; RANDOM_CHUNK as usize];
    let mut files = 0usize;
    for path in files_of(dir, 0, &mut Vec::new()) {
        if files >= RANDOM_FILES || bytes >= RANDOM_BYTES || started.elapsed() >= LIMIT {
            break;
        }
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        files += 1;
        // The middle of the file: a chunk below the end is a read the medium cannot answer from
        // the head it has already cached.
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        let _ = f.seek(SeekFrom::Start(len / 2));
        match f.read(&mut buf) {
            Ok(0) | Err(_) => continue,
            Ok(n) => bytes += n as u64,
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    (bytes > 0).then_some(Reading { bytes, seconds })
}

/// The files of a folder, depth first and no further than [`DEPTH`] levels: a bounded walk for the
/// probe, so a folder of a thousand sub-folders is not a walk of its own. `None` entries (a folder
/// that cannot be read) are skipped.
fn files_of(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Vec<PathBuf> {
    if depth > DEPTH || out.len() >= FILES * 4 {
        return std::mem::take(out);
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return std::mem::take(out);
    };
    for e in entries.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            let mut sub = std::mem::take(out);
            *out = files_of(&p, depth + 1, &mut sub);
        } else if p.is_file() {
            out.push(p);
        }
        if out.len() >= FILES * 4 {
            break;
        }
    }
    std::mem::take(out)
}

/// How deep the probe looks for its sample.
const DEPTH: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;

    /// The classes and the readers they give: a fast medium reads with every thread the budget has,
    /// a slow one with two, and never with zero.
    #[test]
    fn the_medium_decides_the_readers() {
        assert_eq!(Medium::of(2_300e6), Medium::Fast);
        assert_eq!(Medium::of(120e6), Medium::Medium);
        assert_eq!(Medium::of(20e6), Medium::Slow);
        assert_eq!(Medium::Fast.readers(12), 12);
        assert_eq!(Medium::Medium.readers(12), 3);
        assert_eq!(Medium::Slow.readers(12), 2);
        assert_eq!(Medium::Slow.readers(1), 1, "a single core still reads");
        assert_eq!(Medium::Medium.readers(2), 2, "and a small machine is not cut to one");
    }

    /// M32.3: the probe reads a bounded sample of the folder and nothing else — no write, no delete,
    /// and a folder of one small file answers with that file.
    #[test]
    fn a_probe_reads_a_sample_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("photocat-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp folder");
        let file = dir.join("sample.bin");
        if !file.exists() {
            std::fs::write(&file, vec![7u8; 4096]).expect("the fixture");
        }
        let before = std::fs::metadata(&file).expect("the fixture's facts").len();
        let reading = probe(&dir).expect("the folder reads");
        assert!(reading.bytes > 0 && reading.bytes <= SAMPLE_BYTES);
        assert!(reading.bps() > 0.0);
        assert!(reading.seconds <= LIMIT.as_secs_f64() + 0.5);
        let after = std::fs::metadata(&file).expect("the fixture's facts").len();
        assert_eq!(before, after, "the probe does not touch the file it reads");
        assert!(
            probe(&std::env::temp_dir().join("photocat-media-does-not-exist")).is_none(),
            "a folder that is not there has no reading"
        );
    }

    /// M40.1: the scattered probe reads the middle of a few files and keeps nothing. Six files of
    /// 4 MiB answer with six chunks, and none of them is opened for writing.
    #[test]
    fn a_random_probe_reads_the_middle_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("photocat-media-random-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp folder");
        for i in 0..6 {
            let file = dir.join(format!("chunk-{i}.bin"));
            if !file.exists() {
                std::fs::write(&file, vec![i as u8; 4 << 20]).expect("the fixture");
            }
        }
        let reading = probe_random(&dir).expect("the folder reads");
        assert_eq!(reading.bytes, 6 * RANDOM_CHUNK, "one chunk a file, no more");
        assert!(reading.bps() > 0.0);
        assert!(reading.seconds <= LIMIT.as_secs_f64() + 0.5);
        assert!(
            probe_random(&std::env::temp_dir().join("photocat-media-random-absent")).is_none(),
            "a folder that is not there has no reading"
        );
    }
}
