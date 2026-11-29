use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

#[global_allocator]
static ALLOCATOR: ProfileAllocator = ProfileAllocator;

struct ProfileAllocator;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static PHASE: AtomicUsize = AtomicUsize::new(0);
static COUNTERS: [Counters; Phase::COUNT] = [const { Counters::new() }; Phase::COUNT];
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static MEASURED_PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
pub enum Phase {
    Other,
    Decisions,
    Skills,
    Movement,
    Combat,
    Revives,
}

impl Phase {
    const COUNT: usize = Self::Revives as usize + 1;
}

struct Counters {
    allocations: AtomicUsize,
    reallocations: AtomicUsize,
    requested_bytes: AtomicUsize,
}

impl Counters {
    const fn new() -> Self {
        Self { allocations: AtomicUsize::new(0), reallocations: AtomicUsize::new(0), requested_bytes: AtomicUsize::new(0) }
    }

    fn reset(&self) {
        self.allocations.store(0, Relaxed);
        self.reallocations.store(0, Relaxed);
        self.requested_bytes.store(0, Relaxed);
    }

    fn sample(&self) -> AllocationCounters {
        AllocationCounters {
            allocations: self.allocations.load(Relaxed),
            reallocations: self.reallocations.load(Relaxed),
            requested_bytes: self.requested_bytes.load(Relaxed),
        }
    }
}

pub fn begin_phase(phase: Phase) {
    PHASE.store(phase as usize, Relaxed);
}

pub fn live_bytes() -> usize {
    LIVE_BYTES.load(Relaxed)
}

fn record(reallocation: bool, address: *mut u8, old_size: usize, size: usize) {
    if address.is_null() {
        return;
    }
    let live = if size >= old_size {
        LIVE_BYTES.fetch_add(size - old_size, Relaxed) + (size - old_size)
    } else {
        LIVE_BYTES.fetch_sub(old_size - size, Relaxed) - (old_size - size)
    };
    if ACTIVE.load(Relaxed) {
        MEASURED_PEAK_BYTES.fetch_max(live, Relaxed);
        let counters = &COUNTERS[PHASE.load(Relaxed)];
        let counter = if reallocation { &counters.reallocations } else { &counters.allocations };
        counter.fetch_add(1, Relaxed);
        counters.requested_bytes.fetch_add(size, Relaxed);
    }
}

// SAFETY: all allocation methods forward the caller's contract to System.
// The counters do not allocate or touch the memory returned by the allocator.
unsafe impl GlobalAlloc for ProfileAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let address = unsafe { System.alloc(layout) };
        record(false, address, 0, layout.size());
        address
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let address = unsafe { System.alloc_zeroed(layout) };
        record(false, address, 0, layout.size());
        address
    }

    unsafe fn realloc(&self, address: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let address = unsafe { System.realloc(address, layout, new_size) };
        record(true, address, layout.size(), new_size);
        address
    }

    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(address, layout) };
    }
}

#[derive(Default)]
pub struct AllocationCounters {
    pub allocations: usize,
    pub reallocations: usize,
    pub requested_bytes: usize,
}

pub struct AllocationSample {
    by_phase: [AllocationCounters; Phase::COUNT],
    /// Process-wide Rust heap bytes requested through this allocator.
    pub start_live_bytes: usize,
    pub peak_live_bytes: usize,
    pub end_live_bytes: usize,
}

impl AllocationSample {
    pub fn phase(&self, phase: Phase) -> &AllocationCounters {
        &self.by_phase[phase as usize]
    }

    pub fn total(&self) -> AllocationCounters {
        let mut total = AllocationCounters::default();
        for phase in &self.by_phase {
            total.allocations += phase.allocations;
            total.reallocations += phase.reallocations;
            total.requested_bytes += phase.requested_bytes;
        }
        total
    }
}

pub fn measure<T>(run: impl FnOnce() -> T) -> (T, AllocationSample) {
    // The benchmark takes one process-wide sample at a time and waits for Rayon in each tick.
    struct MeasureGuard;
    impl Drop for MeasureGuard {
        fn drop(&mut self) {
            ACTIVE.store(false, Relaxed);
        }
    }

    for counters in &COUNTERS {
        counters.reset();
    }
    begin_phase(Phase::Other);
    let start_live_bytes = live_bytes();
    MEASURED_PEAK_BYTES.store(start_live_bytes, Relaxed);
    ACTIVE.store(true, Relaxed);
    let guard = MeasureGuard;
    let result = run();
    drop(guard);
    let end_live_bytes = live_bytes();
    (result, AllocationSample {
        by_phase: std::array::from_fn(|index| COUNTERS[index].sample()),
        start_live_bytes,
        peak_live_bytes: MEASURED_PEAK_BYTES.load(Relaxed).max(end_live_bytes),
        end_live_bytes,
    })
}
