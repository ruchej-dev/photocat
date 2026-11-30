//! The machine's facts (M30.1, ADR 0057): how many cores it has and how much RAM is present and
//! free.
//!
//! Read once at start and again when the owner opens "Resources"; the result is a plain value, so
//! no handle on a platform API is kept and the numbers cannot go stale between reads. One file,
//! one pair of platform branches: Linux reads `/proc/meminfo`, Windows calls
//! `GlobalMemoryStatusEx`, macOS asks `sysctl` for `hw.memsize` and `host_statistics64` for the
//! free pages.
//!
//! The same file holds the [`Budget`] a pass spends (M30.2): the threads and the bytes the machine
//! can give right now, and a [`Guard`] that holds the memory of one decoded photo until it drops.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::i18n::{self, Lang};

/// The share of the machine a pass may take unless the owner says otherwise (M30).
pub const BUDGET_PERCENT: u64 = 80;

/// What the machine has, in cores and bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MachineFacts {
    /// The cores the OS lets us use (affinity included, not the physical count).
    pub cores: usize,
    /// The RAM the machine has, bytes.
    pub ram_total: u64,
    /// The RAM that can be given out now, bytes: the kernel's estimate, cache included where the
    /// system counts it as reclaimable.
    pub ram_available: u64,
}

impl MachineFacts {
    /// Ask the system. Cheap enough to run at start and on every opening of the Resources page:
    /// one small file on Linux, one `sysctl`/`GlobalMemoryStatusEx` call elsewhere.
    pub fn read() -> MachineFacts {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let (ram_total, ram_available) = memory();
        MachineFacts {
            cores,
            ram_total,
            ram_available: ram_available.min(ram_total),
        }
    }

    /// The threads a pass may use by default: [`BUDGET_PERCENT`] of the cores, never zero, so a
    /// single-core machine still runs one worker.
    pub fn default_threads(&self) -> usize {
        ((self.cores as u64 * BUDGET_PERCENT / 100) as usize).max(1)
    }

    /// The memory a pass may use by default: [`BUDGET_PERCENT`] of what is available now, not of
    /// the total, so a machine already busy with the owner's work gives the pass less.
    pub fn default_ram_limit(&self) -> u64 {
        self.ram_available.saturating_mul(BUDGET_PERCENT) / 100
    }
}

/// The RAM numbers, by system. A failure to read is not a crash: the numbers come back as zero and
/// the caller decides what "unknown" means for it (M30.2: a budget that cannot be sized).
#[cfg(unix)]
fn memory() -> (u64, u64) {
    #[cfg(target_os = "macos")]
    {
        macos::memory()
    }
    #[cfg(not(target_os = "macos"))]
    {
        linux::memory()
    }
}

#[cfg(windows)]
fn memory() -> (u64, u64) {
    windows::memory()
}

#[cfg(not(any(unix, windows)))]
fn memory() -> (u64, u64) {
    (0, 0)
}

/// Linux (and the Unix systems that keep a `/proc`): `MemTotal` and `MemAvailable` in KiB.
#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    pub fn memory() -> (u64, u64) {
        let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
            return (0, 0);
        };
        let mut total = 0u64;
        let mut available = None;
        let mut free = 0u64;
        let mut buffers = 0u64;
        let mut cached = 0u64;
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
                continue;
            };
            let Ok(value) = value.parse::<u64>() else {
                continue;
            };
            let bytes = value * 1024;
            match name {
                "MemTotal:" => total = bytes,
                "MemAvailable:" => available = Some(bytes),
                "MemFree:" => free = bytes,
                "Buffers:" => buffers = bytes,
                "Cached:" => cached = bytes,
                _ => {}
            }
        }
        // `MemAvailable` arrived in Linux 3.14; before it the old estimate was free + buffers +
        // cache, which is what the fallback keeps.
        let available = available.unwrap_or_else(|| free + buffers + cached);
        // A container's ceiling lives in cgroup v2, not in `/proc/meminfo`, which still shows the
        // host (M30.2): without this the budget would promise RAM the container cannot get.
        let available = match cgroup_v2_room() {
            Some(room) => available.min(room),
            None => available,
        };
        (total, available)
    }

    /// The memory the cgroup still allows, when a cgroup v2 limit is set (`memory.max` is not
    /// `max`). The page cache counts as used here: a conservative number is a budget that is
    /// smaller than the machine can give, never larger.
    fn cgroup_v2_room() -> Option<u64> {
        let mine = std::fs::read_to_string("/proc/self/cgroup").ok()?;
        // cgroup v2 is the one hierarchy whose line is `0::/path`.
        let path = mine.lines().find_map(|line| line.strip_prefix("0::"))?;
        let base = std::path::Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/'));
        let limit = std::fs::read_to_string(base.join("memory.max")).ok()?;
        let current = std::fs::read_to_string(base.join("memory.current"))
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok())
            .unwrap_or(0);
        room_from(limit.trim(), current)
    }

    /// The room a `memory.max`/`memory.current` pair leaves. `max` is no limit; anything that is
    /// not a number is no answer at all.
    pub(super) fn room_from(limit: &str, current: u64) -> Option<u64> {
        if limit == "max" || limit.is_empty() {
            return None;
        }
        let limit: u64 = limit.parse().ok()?;
        Some(limit.saturating_sub(current))
    }
}

/// macOS: `hw.memsize` is the RAM the machine has (`sysctl(3)`), and `host_statistics64` with
/// `HOST_VM_INFO64` — the call behind `vm_stat(1)` — gives the page counts. Free plus inactive
/// pages is the conservative "available": a budget smaller than the machine can give, never
/// larger.
#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{CString, c_char, c_int, c_void};

    unsafe extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
    }

    fn sysctl_u64(name: &str) -> Option<u64> {
        let key = CString::new(name).ok()?;
        let mut value = 0u64;
        let mut size = std::mem::size_of::<u64>();
        // SAFETY: `key` is a valid C string, `value` is a `u64` and `size` is its size, so the
        // system call writes at most the bytes the variable holds.
        let rc = unsafe {
            sysctlbyname(
                key.as_ptr(),
                &mut value as *mut u64 as *mut c_void,
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0 && size == std::mem::size_of::<u64>()).then_some(value)
    }

    // The first four fields of Mach's `vm_statistics64`; the tail is kept as raw words because
    // nothing here reads it. `HOST_VM_INFO64_COUNT` is the struct size in `integer_t` units: 38.
    #[repr(C, align(8))]
    struct VmStatistics64 {
        free_count: u32,
        active_count: u32,
        inactive_count: u32,
        wire_count: u32,
        rest: [u32; 34],
    }

    unsafe extern "C" {
        fn mach_host_self() -> u32;
        fn host_statistics64(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
    }

    const HOST_VM_INFO64: c_int = 4;
    const HOST_VM_INFO64_COUNT: u32 = 38;

    pub fn memory() -> (u64, u64) {
        let total = sysctl_u64("hw.memsize").unwrap_or(0);
        let page = sysctl_u64("hw.pagesize").unwrap_or(4096);
        let mut stats = VmStatistics64 {
            free_count: 0,
            active_count: 0,
            inactive_count: 0,
            wire_count: 0,
            rest: [0; 34],
        };
        let mut count = HOST_VM_INFO64_COUNT;
        // SAFETY: the call fills a `vm_statistics64`; `stats` holds exactly 38 32-bit words and
        // `count` says so, as Mach expects.
        let rc = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                &mut stats as *mut VmStatistics64 as *mut c_int,
                &mut count,
            )
        };
        let available = if rc == 0 {
            (stats.free_count as u64 + stats.inactive_count as u64) * page
        } else {
            // Without the statistics the total is the only honest number left: the budget stays
            // below 80 % of the RAM instead of claiming memory that may be in use.
            total
        };
        (total, available)
    }
}

/// Windows: `GlobalMemoryStatusEx` (kernel32) reports the physical RAM and what of it is available
/// to the process right now, cache and standby list included.
#[cfg(windows)]
mod windows {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    pub fn memory() -> (u64, u64) {
        let mut status = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            memory_load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page_file: 0,
            avail_page_file: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended_virtual: 0,
        };
        // SAFETY: `length` is the size of the struct, which is what the call checks before it
        // writes its fields.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 {
            (0, 0)
        } else {
            (status.total_phys, status.avail_phys)
        }
    }
}

/// The bytes one photo needs while it is decoded (M30.2): the file buffer plus the frame.
///
/// A decoded `RGB8` frame is three bytes a pixel, the grey copy the dHash and the sharpness read
/// is one, and the scaled copy and the encoder's buffers make up the rest — seven bytes a pixel.
/// A 24-megapixel shot is ~168 MB, a 12-megapixel one ~84 MB: the ~100 MB the plan names.
pub fn photo_bytes(width: u32, height: u32) -> u64 {
    width as u64 * height as u64 * 7
}

/// The frame the budget assumes when the header does not answer (a broken file, a video): a
/// 24-megapixel photo, the common top of a phone camera.
pub const REFERENCE_PHOTO: (u32, u32) = (6000, 4000);

/// The memory one file reserves while a pass handles it: its own bytes plus the decoded frame,
/// or the reference frame when the size is unknown (M30.2).
pub fn photo_reserve(file_bytes: u64, dimensions: Option<(u32, u32)>) -> u64 {
    let (w, h) = dimensions.unwrap_or(REFERENCE_PHOTO);
    file_bytes.saturating_add(photo_bytes(w, h))
}

/// The budget of a machine whose RAM cannot be read: a conservative guess, said out loud rather
/// than pretending the machine is empty.
const UNKNOWN_RAM_LIMIT: u64 = 2 << 30;

/// The threads and the memory one pass may use at a time (M30.2).
///
/// The defaults are [`BUDGET_PERCENT`] of the cores and of the RAM available now; the settings can
/// only lower them, so the 80 % rule is a ceiling and not a suggestion. A pass asks for the
/// memory of one file before it decodes it and gets a [`Guard`], which gives the bytes back when
/// it drops — the peak reservation is what the pass actually holds, and a worker that does not fit
/// waits instead of pushing the machine into swap.
#[derive(Debug)]
pub struct Budget {
    threads: usize,
    mem_limit: u64,
    state: Mutex<State>,
    freed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    used: u64,
    peak: u64,
    waits: usize,
    waited: Duration,
}

/// What a pass spent of its budget: the peak reservation, how many times a worker waited for
/// memory and how long it waited in total (M30.2).
#[derive(Debug, Clone, Copy, Default)]
pub struct Spend {
    pub peak: u64,
    pub waits: usize,
    pub waited: Duration,
}

impl Spend {
    /// One sentence for a pass report when workers had to wait for memory, empty otherwise.
    pub fn note(&self, lang: Lang) -> String {
        if self.waits == 0 {
            return String::new();
        }
        i18n::fill(
            lang,
            " ({} s waiting for memory)",
            &[format!("{:.1}", self.waited.as_secs_f64())],
        )
    }
}

impl Budget {
    /// The budget of this machine, with the settings' cap on threads (today
    /// `settings.index_jobs`; M30.3 replaces a stored number with `auto | N`).
    pub fn for_machine(threads: Option<usize>) -> Budget {
        Budget::new(MachineFacts::read(), threads, None)
    }

    /// The budget of the given facts. `threads` and `memory` are the settings' caps — `None`
    /// takes the automatic value, and a cap above the automatic one is ignored: the settings
    /// lower the 80 %, they never raise it.
    pub fn new(facts: MachineFacts, threads: Option<usize>, memory: Option<u64>) -> Budget {
        let auto_threads = facts.default_threads();
        let threads = threads
            .map(|n| n.max(1))
            .unwrap_or(auto_threads)
            .min(auto_threads);
        let auto_memory = facts.default_ram_limit();
        let auto_memory = if auto_memory == 0 {
            UNKNOWN_RAM_LIMIT
        } else {
            auto_memory
        };
        let mem_limit = memory
            .filter(|m| *m > 0)
            .map(|m| m.min(auto_memory))
            .unwrap_or(auto_memory);
        // A machine with many cores and little RAM gets fewer workers: every worker holds one
        // photo, so the number of photos the memory can feed is the real ceiling.
        let fit = (mem_limit / photo_reserve(0, None)).max(1) as usize;
        Budget {
            threads: threads.min(fit).max(1),
            mem_limit,
            state: Mutex::new(State::default()),
            freed: Condvar::new(),
        }
    }

    /// The threads a pass may start: the settings' cap, the 80 % of the cores, and never more
    /// workers than the memory can feed.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// The memory a pass may hold at once, bytes.
    pub fn mem_limit(&self) -> u64 {
        self.mem_limit
    }

    /// The memory reserved right now, bytes.
    pub fn used(&self) -> u64 {
        self.lock().used
    }

    /// Reserve `bytes` until the guard drops. A file larger than the budget takes the whole
    /// budget and is decoded alone; a reservation that does not fit waits for the others to give
    /// their memory back, and the wait is counted in [`Budget::spend`].
    pub fn acquire(&self, bytes: u64) -> Guard<'_> {
        let bytes = bytes.clamp(1, self.mem_limit);
        let mut state = self.lock();
        if state.used.saturating_add(bytes) > self.mem_limit {
            let start = Instant::now();
            while state.used.saturating_add(bytes) > self.mem_limit && state.used > 0 {
                state = self.freed.wait(state).unwrap_or_else(|e| e.into_inner());
            }
            state.waits += 1;
            state.waited += start.elapsed();
        }
        state.used = state.used.saturating_add(bytes);
        state.peak = state.peak.max(state.used);
        drop(state);
        Guard {
            budget: self,
            bytes,
        }
    }

    /// What the pass spent so far: one snapshot for the report.
    pub fn spend(&self) -> Spend {
        let state = self.lock();
        Spend {
            peak: state.peak,
            waits: state.waits,
            waited: state.waited,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The memory of one file, held while it is decoded: dropping it gives the bytes back to the
/// budget and wakes the workers that waited (M30.2).
pub struct Guard<'a> {
    budget: &'a Budget,
    bytes: u64,
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let mut state = self.budget.lock();
        state.used = state.used.saturating_sub(self.bytes);
        drop(state);
        self.budget.freed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_has_cores_and_ram_and_available_never_exceeds_total() {
        let facts = MachineFacts::read();
        assert!(facts.cores >= 1, "the core count is never zero");
        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        assert!(
            facts.ram_total > 0,
            "the RAM size is not read on this system"
        );
        assert!(
            facts.ram_available <= facts.ram_total,
            "available {} is above total {}",
            facts.ram_available,
            facts.ram_total
        );
    }

    #[test]
    fn the_default_budget_is_eighty_percent_and_never_zero() {
        let small = MachineFacts {
            cores: 1,
            ram_total: 2 << 30,
            ram_available: 2 << 30,
        };
        assert_eq!(small.default_threads(), 1);
        assert_eq!(small.default_ram_limit(), (2u64 << 30) * 80 / 100);

        let machine = MachineFacts {
            cores: 16,
            ram_total: 32 << 30,
            ram_available: 16 << 30,
        };
        assert_eq!(machine.default_threads(), 12);
        assert_eq!(machine.default_ram_limit(), (16u64 << 30) * 80 / 100);
    }

    /// M30.2: the frame estimate is `w * h * 7`, and a missing header falls back to the
    /// 24-megapixel reference instead of reserving nothing.
    #[test]
    fn a_photo_reserves_the_file_and_the_decoded_frame() {
        assert_eq!(photo_bytes(6000, 4000), 168_000_000);
        assert_eq!(photo_reserve(0, Some((6000, 4000))), 168_000_000);
        assert_eq!(photo_reserve(1_000_000, Some((6000, 4000))), 169_000_000);
        assert_eq!(
            photo_reserve(0, None),
            photo_bytes(REFERENCE_PHOTO.0, REFERENCE_PHOTO.1),
            "an unknown frame is the reference, not zero"
        );
    }

    /// M30.2: the settings can lower the 80 % and never raise it; a machine with little RAM gets
    /// fewer workers than its core count would allow.
    #[test]
    fn the_budget_is_eighty_percent_never_zero_and_never_raised_by_the_settings() {
        let machine = MachineFacts {
            cores: 16,
            ram_total: 32 << 30,
            ram_available: 16 << 30,
        };
        let automatic = Budget::new(machine, None, None);
        assert_eq!(automatic.threads(), 12);
        assert_eq!(automatic.mem_limit(), (16u64 << 30) * 80 / 100);
        assert_eq!(Budget::new(machine, Some(4), None).threads(), 4);
        assert_eq!(
            Budget::new(machine, Some(64), None).threads(),
            12,
            "a setting above the 80 % is ignored"
        );
        assert_eq!(
            Budget::new(machine, None, Some(1 << 30)).mem_limit(),
            1 << 30
        );
        assert_eq!(
            Budget::new(machine, None, Some(64 << 30)).mem_limit(),
            (16u64 << 30) * 80 / 100,
            "the memory setting is a cap too"
        );
        assert_eq!(
            Budget::new(machine, Some(0), None).threads(),
            1,
            "a pass always gets one worker"
        );

        // 16 cores but 1 GiB available: 0.8 GiB is five 24-megapixel frames, so five workers.
        let tight = MachineFacts {
            cores: 16,
            ram_total: 4 << 30,
            ram_available: 1 << 30,
        };
        assert_eq!(Budget::new(tight, None, None).threads(), 5);

        let single = MachineFacts {
            cores: 1,
            ram_total: 2 << 30,
            ram_available: 2 << 30,
        };
        assert_eq!(Budget::new(single, None, None).threads(), 1);

        // A machine that does not answer still gets a conservative budget, and a setting above it
        // is lowered rather than trusted.
        let unknown = MachineFacts {
            cores: 4,
            ram_total: 0,
            ram_available: 0,
        };
        assert_eq!(
            Budget::new(unknown, None, None).mem_limit(),
            UNKNOWN_RAM_LIMIT
        );
        assert_eq!(
            Budget::new(unknown, None, Some(4 << 30)).mem_limit(),
            UNKNOWN_RAM_LIMIT
        );
    }

    /// M30.2: a reservation is held until its guard drops, and a worker that does not fit waits
    /// instead of taking memory that is already promised.
    #[test]
    fn a_reservation_waits_for_room_and_counts_the_wait() {
        let facts = MachineFacts {
            cores: 4,
            ram_total: 4 << 30,
            ram_available: 4 << 30,
        };
        let budget = std::sync::Arc::new(Budget::new(facts, Some(1), Some(1000)));
        assert_eq!(budget.mem_limit(), 1000);
        let held = budget.acquire(600);
        assert_eq!(budget.used(), 600);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let waiter = {
            let budget = budget.clone();
            std::thread::spawn(move || {
                started_tx.send(()).expect("the main thread is waiting");
                let guard = budget.acquire(600);
                done_tx.send(()).expect("the main thread is waiting");
                drop(guard);
            })
        };
        // The worker has entered `acquire` and cannot have taken the 600 bytes that are held:
        // give it a moment and check that it has not finished.
        started_rx.recv().expect("the worker started");
        std::thread::sleep(Duration::from_millis(50));
        assert!(
            done_rx.try_recv().is_err(),
            "the second worker took memory that was already promised"
        );
        assert_eq!(budget.spend().waits, 0, "it is waiting, not served");
        drop(held);
        done_rx.recv().expect("the worker got the memory back");
        waiter.join().expect("the second worker finishes once the guard drops");
        assert_eq!(budget.spend().waits, 1, "the second worker waited for the first");
        assert_eq!(budget.used(), 0, "every byte came back");
    }

    /// M30.2: a pass that waited for memory says so, in the language of its report.
    #[test]
    fn a_waiting_pass_says_so_in_both_languages() {
        assert_eq!(Spend::default().note(Lang::En), "", "no wait, no sentence");
        let spend = Spend {
            peak: 1 << 20,
            waits: 1,
            waited: Duration::from_millis(1234),
        };
        assert_eq!(spend.note(Lang::En), " (1.2 s waiting for memory)");
        assert!(spend.note(Lang::Ru).contains("ожидании памяти"));
    }

    /// M30.2: one file bigger than the whole budget takes the whole budget and does not hang.
    #[test]
    fn a_file_larger_than_the_budget_takes_it_all_and_does_not_hang() {
        let facts = MachineFacts {
            cores: 2,
            ram_total: 2 << 30,
            ram_available: 2 << 30,
        };
        let budget = Budget::new(facts, Some(1), Some(4096));
        let guard = budget.acquire(u64::MAX);
        assert_eq!(budget.used(), budget.mem_limit());
        assert_eq!(budget.spend().peak, budget.mem_limit());
        drop(guard);
        assert_eq!(budget.used(), 0);
    }

    /// M30.2: a cgroup v2 ceiling is read when one is set, and `max` means the host's numbers are
    /// the answer.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_cgroup_limit_is_a_ceiling_and_max_is_no_limit() {
        assert_eq!(linux::room_from("max", 10), None);
        assert_eq!(linux::room_from("", 10), None);
        assert_eq!(linux::room_from("not a number", 10), None);
        assert_eq!(linux::room_from("4294967296", 1 << 30), Some(3 << 30));
        assert_eq!(
            linux::room_from("1", 2),
            Some(0),
            "a full cgroup leaves no room, not a wrapped number"
        );
    }

    /// The cost of one read, so "cheap enough to run at start" is a number and not a promise
    /// (`cargo test --release -- --ignored machine_facts_measurement --nocapture`).
    #[test]
    #[ignore]
    fn machine_facts_measurement() {
        let mut facts = MachineFacts {
            cores: 0,
            ram_total: 0,
            ram_available: 0,
        };
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            facts = MachineFacts::read();
        }
        println!(
            "MachineFacts::read: {:?} per read — {} cores, {} B total, {} B available",
            start.elapsed() / 1000,
            facts.cores,
            facts.ram_total,
            facts.ram_available
        );
    }
}
