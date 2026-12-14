// SPDX-License-Identifier: GPL-3.0-or-later

//! The Sessions the Gpu Profiler measures Zones in.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{
        profiler::{Profiler, ZoneHandle},
        wrapper::QueryPoolWrapper,
    },
};

/// The number of timestamps one Session holds: the begin and the end of each Zone it measures.
pub(crate) const CHUNK: u32 = 64;

/// The number of Zone instances one Session measures.
pub(crate) const ZONES_PER_SESSION: usize = CHUNK as usize / 2;

/// The number of Sessions one Gpu measures with: two Device Frames of the Frame budget.
pub(crate) const SESSIONS: usize = 16;

/// The number of Zone instances one Frame may measure.
pub(crate) const ZONES_PER_FRAME: usize = SESSIONS * ZONES_PER_SESSION / 2;

const _: () = assert!(
    SESSIONS * ZONES_PER_SESSION == 2 * ZONES_PER_FRAME,
    "the pool holds twice the Zone instances of one Frame, because two Device Frames can be in flight"
);

/// The bit of an entry that marks its Zone as reported to Tracy.
const TRACY: u64 = 1 << 63;

/// The shift of the Profiler index in an entry.
const PROFILER_SHIFT: u32 = 32;

/// The mask of the Zone index in an entry.
const ZONE_MASK: u64 = u32::MAX as u64;

/// The place of one Session in the Session pool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SessionIndex(u32);

impl SessionIndex {
    /// The index that names no Session.
    pub(crate) const NONE: Self = Self(u32::MAX);

    /// The Session the raw index names, or [`SessionIndex::NONE`].
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// The raw index, for the atomics a recording keeps.
    pub(crate) fn raw(self) -> u32 {
        self.0
    }

    /// Reports whether this index names no Session.
    pub(crate) fn is_none(self) -> bool {
        self.0 == u32::MAX
    }

    fn slot(self) -> usize {
        self.0 as usize
    }
}

/// One query pool of [`CHUNK`] timestamps, and the Zones the recording that holds it measures.
///
/// One recording holds a Session alone, so the atomics a Zone touches have one writer and need no
/// lock. The pool hands a Session out only after a border read what it measured, and the Fence
/// that orders the Submission publishes the writes to the border that reads them.
pub(crate) struct Session {
    index: u32,
    pool: vk::QueryPool,
    entries: [AtomicU64; ZONES_PER_SESSION],
    written: AtomicU32,
    next: AtomicU32,
    generation: AtomicU64,
}

impl Session {
    fn new(index: u32, pool: vk::QueryPool) -> Self {
        Self {
            index,
            pool,
            entries: std::array::from_fn(|_| AtomicU64::new(0)),
            written: AtomicU32::new(0),
            next: AtomicU32::new(SessionIndex::NONE.raw()),
            generation: AtomicU64::new(0),
        }
    }

    /// The Vulkan query pool this Session measures in.
    pub(crate) fn pool(&self) -> vk::QueryPool {
        self.pool
    }

    /// The Tracy query id of `query`, which is the id Tracy draws its timestamp at.
    pub(crate) fn id(&self, query: u32) -> u16 {
        u16::try_from(self.index * CHUNK + query).expect("the Gpu fits the Tracy query ids")
    }

    /// The number of timestamps the recording wrote, which is even.
    pub(crate) fn written(&self) -> u32 {
        self.written.load(Ordering::Acquire)
    }

    /// Reports whether the recording filled every Zone of this Session.
    pub(crate) fn is_full(&self) -> bool {
        self.written.load(Ordering::Relaxed) >= CHUNK
    }

    /// The entry of the Zone that wrote the pair `pair`.
    pub(crate) fn entry(&self, pair: usize) -> u64 {
        self.entries[pair].load(Ordering::Relaxed)
    }

    /// Reserves the two timestamps of one Zone and returns the begin query.
    ///
    /// # Panics
    ///
    /// Panics when the recording already filled every Zone of this Session.
    pub(crate) fn reserve(&self, profiler: Profiler, zone: ZoneHandle, tracy: bool) -> u32 {
        let begin = self.written.load(Ordering::Relaxed);
        assert!(
            begin + 2 <= CHUNK,
            "the recording fills the Zones of its Session"
        );
        let entry = (u64::from(profiler.index()) << PROFILER_SHIFT) | u64::from(zone.index());
        let entry = if tracy { entry | TRACY } else { entry };
        self.entries[(begin / 2) as usize].store(entry, Ordering::Relaxed);
        self.written.store(begin + 2, Ordering::Release);
        begin
    }

    /// Links the Session the recording continues in once this one is full.
    pub(crate) fn link(&self, next: SessionIndex) {
        self.next.store(next.raw(), Ordering::Relaxed);
    }

    /// The Session the recording continued in, or [`SessionIndex::NONE`].
    pub(crate) fn next(&self) -> SessionIndex {
        SessionIndex::from_raw(self.next.load(Ordering::Relaxed))
    }

    /// The Tracy generation the spans of this recording belong to.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// Marks the spans of this recording as belonging to `generation`.
    pub(crate) fn set_generation(&self, generation: u64) {
        self.generation.store(generation, Ordering::Relaxed);
    }

    fn reset(&self) {
        self.written.store(0, Ordering::Relaxed);
        self.next.store(SessionIndex::NONE.raw(), Ordering::Relaxed);
        self.generation.store(0, Ordering::Relaxed);
    }
}

/// The Profiler index an entry names.
pub(crate) fn entry_profiler(entry: u64) -> u32 {
    ((entry >> PROFILER_SHIFT) & ZONE_MASK) as u32
}

/// The Zone index an entry names.
pub(crate) fn entry_zone(entry: u64) -> u32 {
    (entry & ZONE_MASK) as u32
}

/// Reports whether the Zone of an entry is reported to Tracy.
pub(crate) fn entry_has_span(entry: u64) -> bool {
    entry & TRACY != 0
}

/// Every Session of one Gpu: the query pools, the Sessions no recording holds, and the Sessions a
/// Submission handed to the Gpu and no border read yet.
pub(crate) struct SessionPool {
    sessions: Vec<Session>,
    state: Mutex<PoolState>,
}

struct PoolState {
    free: Vec<SessionIndex>,
    submitted: ArrayVec<SessionIndex, SESSIONS>,
}

impl SessionPool {
    /// Creates the [`SESSIONS`] query pools of one Gpu.
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::TIMESTAMP)
            .query_count(CHUNK);
        let pools = (0..SESSIONS)
            .map(|_| QueryPoolWrapper::new(device, &info))
            .collect::<Result<Vec<_>, _>>()?;
        let sessions = pools
            .into_iter()
            .enumerate()
            .map(|(index, pool)| Session::new(index as u32, pool.take()))
            .collect::<Vec<_>>();
        let free = (0..SESSIONS)
            .rev()
            .map(|index| SessionIndex::from_raw(index as u32))
            .collect();
        Ok(Self {
            sessions,
            state: Mutex::new(PoolState {
                free,
                submitted: ArrayVec::new(),
            }),
        })
    }

    /// The Session `index` names.
    pub(crate) fn session(&self, index: SessionIndex) -> &Session {
        &self.sessions[index.slot()]
    }

    /// Takes a free Session for one recording, and clears the queries it holds.
    ///
    /// # Panics
    ///
    /// Panics when no Session is free: the Gpu keeps [`SESSIONS`] Sessions of
    /// [`ZONES_PER_SESSION`] Zone instances, twice the [`ZONES_PER_FRAME`] a Frame measures, and a
    /// Session that no border read yet stays in use.
    pub(crate) fn take(&self, device: &ash::Device) -> SessionIndex {
        let index = match self.state.lock().free.pop() {
            Some(index) => index,
            None => panic!(
                "the Gpu has a free Session: all {SESSIONS} Sessions of {ZONES_PER_SESSION} Zone instances are in use"
            ),
        };
        let session = self.session(index);
        session.reset();
        // SAFETY: `session.pool()` is a query pool this Gpu created with `CHUNK` timestamp
        // queries, and the call resets that whole range. The Session was free, so the Gpu finished
        // the work that last wrote it and a border read its results, and the Gpu was opened with
        // `host_query_reset`, which is what lets the host reset a pool.
        unsafe { device.reset_query_pool(session.pool(), 0, CHUNK) };
        index
    }

    /// Hands the Sessions of one recording to the Gpu, so a border reads them once it is done.
    ///
    /// `generation` is the Tracy generation of the recording, which every Session of the chain takes,
    /// so a reconnect drops the spans of the whole recording.
    pub(crate) fn submit(&self, head: SessionIndex, generation: u64) {
        let mut state = self.state.lock();
        let mut index = head;
        while !index.is_none() {
            self.session(index).set_generation(generation);
            state.submitted.push(index);
            index = self.session(index).next();
        }
    }

    /// Returns the Sessions of a recording that never reached the Gpu to the free list.
    pub(crate) fn release(&self, head: SessionIndex) {
        let mut state = self.state.lock();
        let mut index = head;
        while !index.is_none() {
            state.free.push(index);
            index = self.session(index).next();
        }
    }

    /// Reads every Session a Submission handed to the Gpu, and returns the ones `read` finishes
    /// with to the free list.
    ///
    /// `read` reports whether it read the Session. A Session it does not read stays in the pool
    /// for the next border, so this never waits.
    pub(crate) fn drain(&self, mut read: impl FnMut(&Session) -> bool) {
        let mut state = self.state.lock();
        let mut at = 0;
        while at < state.submitted.len() {
            if read(self.session(state.submitted[at])) {
                let done = state.submitted.remove(at);
                state.free.push(done);
            } else {
                at += 1;
            }
        }
    }

    /// Destroys every query pool of this Gpu.
    pub(crate) fn dispose(&self, device: &ash::Device) {
        for session in self.sessions.iter() {
            // SAFETY: `session.pool()` is a query pool this Gpu created, `dispose` runs once,
            // after the Gpu waited idle, and `None` matches the default allocation callbacks the
            // Vulkan Instance was created with.
            unsafe { device.destroy_query_pool(session.pool(), None) };
        }
    }
}
