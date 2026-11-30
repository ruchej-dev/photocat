//! The machine's facts (M30.1, ADR 0057): how many cores it has and how much RAM is present and
//! free.
//!
//! Read once at start and again when the owner opens "Resources"; the result is a plain value, so
//! no handle on a platform API is kept and the numbers cannot go stale between reads. One file,
//! one pair of platform branches: Linux reads `/proc/meminfo`, Windows calls
//! `GlobalMemoryStatusEx`, macOS asks `sysctl` for `hw.memsize` and `host_statistics64` for the
//! free pages.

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
        (total, available)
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
