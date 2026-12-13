// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::VecDeque,
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use ash::vk;
use containers::{Handle, decl_handle};
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{GraphicsDevice, Resolver, tracy, wrapper::QueryPoolWrapper},
};

const DEFAULT_WINDOW: usize = 120;
const DEFAULT_ZONES: usize = 64;
const DEFAULT_SESSIONS: usize = 16;
const TAG_LIMIT: u32 = 4_095;

static NEXT_TAG: AtomicU32 = AtomicU32::new(0);

decl_handle!(
    /// The name of one Zone a [`Profiler`] measures.
    pub struct ZoneHandle
);

/// Declares a [`Profiler`].
///
/// The window is the number of Samples a Zone keeps. The zone count is the number of Zones one
/// recording may measure. The session count is the number of recordings the Profiler measures at
/// the same time.
#[derive(Debug, Clone, Copy)]
pub struct ProfilerDecl {
    window: usize,
    zones: usize,
    sessions: usize,
}

impl ProfilerDecl {
    /// A declaration with a window of 120 Samples, 64 Zones per recording and 16 sessions.
    #[must_use]
    pub fn new() -> Self {
        Self {
            window: DEFAULT_WINDOW,
            zones: DEFAULT_ZONES,
            sessions: DEFAULT_SESSIONS,
        }
    }

    /// The same declaration with a window of `samples` Samples per Zone.
    ///
    /// # Panics
    ///
    /// Panics when `samples` is zero.
    #[must_use]
    pub fn window(mut self, samples: usize) -> Self {
        assert!(samples > 0, "a window holds at least one Sample");
        self.window = samples;
        self
    }

    /// The same declaration with room for `count` Zones in one recording.
    ///
    /// # Panics
    ///
    /// Panics when `count` is zero.
    #[must_use]
    pub fn zones(mut self, count: usize) -> Self {
        assert!(count > 0, "a recording measures at least one Zone");
        self.zones = count;
        self
    }

    /// The same declaration with `count` recordings measured at the same time.
    ///
    /// A recording that finds no free session panics.
    ///
    /// # Panics
    ///
    /// Panics when `count` is zero.
    #[must_use]
    pub fn sessions(mut self, count: usize) -> Self {
        assert!(count > 0, "a Profiler keeps at least one session");
        self.sessions = count;
        self
    }
}

impl Default for ProfilerDecl {
    fn default() -> Self {
        Self::new()
    }
}

/// The statistics of one Zone over its window of Samples.
#[derive(Debug, Clone)]
pub struct ZoneStats {
    /// The handle that names this Zone.
    pub handle: ZoneHandle,
    /// The name this Zone was declared with.
    pub name: String,
    /// How many Samples the statistics cover.
    pub samples: usize,
    /// The shortest Sample.
    pub min: Duration,
    /// The first quartile: a quarter of the Samples are shorter.
    pub q1: Duration,
    /// The median Sample.
    pub median: Duration,
    /// The third quartile: three quarters of the Samples are shorter.
    pub q3: Duration,
    /// The longest Sample.
    pub max: Duration,
    /// The mean of the Samples.
    pub mean: Duration,
}

/// The Zones a [`Profiler`] measured, with their statistics.
#[derive(Debug, Clone)]
pub struct ProfileReport {
    /// Every Zone with at least one Sample, in declaration order.
    pub zones: Vec<ZoneStats>,
    /// How many recordings found no free session, since the Profiler was created.
    ///
    /// A recording that finds none panics, so this stays zero.
    pub recordings_unmeasured: u64,
    /// How many Zones did not fit in their recording, since the Profiler was created.
    ///
    /// A recording whose Zone list is full panics, so this stays zero.
    pub zones_unmeasured: u64,
}

/// Measures the Gpu time of Zones over a window of Samples.
///
/// A Profiler owns the timestamp queries and the completion signals it needs. It never waits on the
/// Gpu: [`report`](Profiler::report) reads whatever finished recordings hold and returns an empty
/// or partial report while the Gpu has not caught up. A Profiler is a cheap handle and may be
/// cloned.
#[derive(Clone)]
pub struct Profiler {
    inner: Arc<ProfilerInner>,
}

impl fmt::Debug for Profiler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Profiler")
            .field("tag", &self.inner.tag)
            .field("window", &self.inner.window)
            .finish_non_exhaustive()
    }
}

struct ProfilerInner {
    device: Arc<GraphicsDevice>,
    tag: u32,
    window: usize,
    timestamp_period: f64,
    timestamp_mask: u64,
    tracy: tracy::Context,
    state: Mutex<State>,
}

struct State {
    zones: Vec<Zone>,
    sessions: Vec<Session>,
    /// The Sessions that no recording holds, ready for the next one.
    free: Vec<usize>,
    /// The Sessions a recording submitted outside a Device Frame. `poll` reads one once the Gpu
    /// wrote it.
    waiting: Vec<usize>,
    scratch: Vec<u64>,
    pending: Vec<(usize, u64)>,
    tracy_pending: Vec<(u64, u16, u64)>,
    recordings_unmeasured: u64,
    zones_unmeasured: u64,
}

struct Zone {
    name: String,
    samples: VecDeque<u64>,
}

struct Session {
    pool: vk::QueryPool,
    capacity: u32,
    entries: Vec<Entry>,
    written: u32,
}

struct Entry {
    zone: ZoneHandle,
    begin: u32,
    tracy: Option<TracyZone>,
}

#[derive(Clone, Copy)]
struct TracyZone {
    start: u16,
    end: u16,
    generation: u64,
}

pub(crate) struct ZoneStart {
    pub(crate) pool: vk::QueryPool,
    pub(crate) begin: u32,
    pub(crate) tracy: tracy::Span,
}

impl ProfilerInner {
    fn new(device: Arc<GraphicsDevice>, decl: ProfilerDecl) -> Result<Self, BackendError> {
        let tag = NEXT_TAG.fetch_add(1, Ordering::Relaxed);
        assert!(tag < TAG_LIMIT, "at most {TAG_LIMIT} Profilers per process");
        let raw = device.raw();
        let instance = device.instance().raw();
        let physical = device.physical_device();
        // SAFETY: `instance` is the Instance of this Gpu's device and `physical` is the
        // Physical Gpu that device was opened from, so the two handles belong together.
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        // SAFETY: as above, `instance` and `physical` are the handles this Gpu was opened from.
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let family = device.main_queue().family_index as usize;
        let valid_bits = families
            .get(family)
            .map_or(0, |family| family.timestamp_valid_bits);
        if valid_bits == 0 {
            return Err(BackendError::FeatureNotPresent);
        }
        let timestamp_mask = if valid_bits >= 64 {
            u64::MAX
        } else {
            (1u64 << valid_bits) - 1
        };
        let capacity = u32::try_from(
            decl.zones
                .checked_mul(2)
                .expect("the zone count fits a query pool"),
        )
        .expect("the zone count fits a query pool");
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::TIMESTAMP)
            .query_count(capacity);
        let sessions = (0..decl.sessions)
            .map(|_| QueryPoolWrapper::new(raw, &info))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|pool| Session {
                pool: pool.take(),
                capacity,
                entries: Vec::with_capacity(decl.zones),
                written: 0,
            })
            .collect::<Vec<_>>();
        let timestamp_period = properties.limits.timestamp_period as f64;
        let tracy = tracy::Context::new(
            &device,
            timestamp_period,
            u64::from(capacity) * decl.sessions as u64,
        );
        Ok(Self {
            device,
            tag,
            window: decl.window,
            timestamp_period,
            timestamp_mask,
            tracy,
            state: Mutex::new(State {
                zones: Vec::new(),
                free: (0..sessions.len()).collect(),
                sessions,
                waiting: Vec::new(),
                scratch: Vec::new(),
                pending: Vec::new(),
                tracy_pending: Vec::new(),
                recordings_unmeasured: 0,
                zones_unmeasured: 0,
            }),
        })
    }

    /// Names a Zone once. The same name returns the same handle.
    ///
    /// # Panics
    ///
    /// Panics when the Profiler already holds the most Zones a handle can name.
    pub fn zone(&self, name: &str) -> ZoneHandle {
        let mut state = self.state.lock();
        if let Some(index) = state.zones.iter().position(|zone| zone.name == name) {
            return ZoneHandle::from_parts(index, self.tag);
        }
        let index = state.zones.len();
        assert!(
            index < (1usize << 20),
            "a Profiler names at most 2^20 Zones"
        );
        state.zones.push(Zone {
            name: name.to_owned(),
            samples: VecDeque::with_capacity(self.window),
        });
        ZoneHandle::from_parts(index, self.tag)
    }

    /// Reads the finished recordings without waiting and returns the statistics of every Zone.
    ///
    /// The report holds only the Samples the Gpu already wrote, so it can be empty or shorter
    /// than the window while the Gpu has not caught up. Call it once per window of Frames.
    pub fn report(&self) -> ProfileReport {
        self.device.read_profiler_sessions();
        let mut state = self.state.lock();
        self.poll(&mut state);
        let mut zones = Vec::with_capacity(state.zones.len());
        for (index, zone) in state.zones.iter().enumerate() {
            if zone.samples.is_empty() {
                continue;
            }
            let mut sorted = zone
                .samples
                .iter()
                .map(|&ticks| ticks as f64 * self.timestamp_period)
                .collect::<Vec<_>>();
            sorted.sort_by(|a, b| a.partial_cmp(b).expect("a timestamp is finite"));
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            zones.push(ZoneStats {
                handle: ZoneHandle::from_parts(index, self.tag),
                name: zone.name.clone(),
                samples: sorted.len(),
                min: nanos(sorted[0]),
                q1: nanos(percentile(&sorted, 0.25)),
                median: nanos(percentile(&sorted, 0.5)),
                q3: nanos(percentile(&sorted, 0.75)),
                max: nanos(sorted[sorted.len() - 1]),
                mean: nanos(mean),
            });
        }
        ProfileReport {
            zones,
            recordings_unmeasured: state.recordings_unmeasured,
            zones_unmeasured: state.zones_unmeasured,
        }
    }

    /// Takes a Session for one recording, and clears the queries it holds.
    ///
    /// # Panics
    ///
    /// Panics when every Session is in flight.
    pub(crate) fn begin_session(&self) -> usize {
        let mut state = self.state.lock();
        self.poll(&mut state);
        let Some(index) = state.free.pop() else {
            panic!("every Session of the Profiler is in flight");
        };
        let session = &mut state.sessions[index];
        // SAFETY: `session.pool` is a query pool `QueryPoolWrapper::new` created on this device
        // with `capacity` timestamp queries, and it is reset over that whole range. The Session
        // was free, so the recording that last used the pool was already read, and the Gpu was
        // opened with the `host_query_reset` feature, which is what lets the host reset a pool.
        unsafe {
            self.device
                .raw()
                .reset_query_pool(session.pool, 0, session.capacity)
        };
        session.entries.clear();
        session.written = 0;
        index
    }

    /// Reserves the two queries of one Zone inside the Session of a recording.
    ///
    /// # Panics
    ///
    /// Panics when the recording already fills the Zones of its Session.
    pub(crate) fn begin_zone(&self, session: usize, zone: ZoneHandle) -> ZoneStart {
        assert!(
            zone.generation() == self.tag,
            "the Zone handle belongs to another Profiler"
        );
        let mut state = self.state.lock();
        let index = zone.index();
        assert!(
            index < state.zones.len(),
            "the Zone handle belongs to another Profiler"
        );
        assert!(
            state.sessions[session].written < state.sessions[session].capacity,
            "the recording fills the Zones of its Session"
        );
        let (pool, capacity, begin) = {
            let session = &mut state.sessions[session];
            let begin = session.written;
            session.written += 2;
            (session.pool, session.capacity, begin)
        };
        let (tracy, tracy_ids) = if self.tracy.is_active() && tracy::is_connected() {
            let start = u16::try_from(session as u32 * capacity + begin)
                .expect("the Profiler fits the Tracy query ids");
            let end = start + 1;
            let span = self.tracy.span(&state.zones[index].name, start, end);
            if span.is_active() {
                let generation = span.generation();
                (
                    span,
                    Some(TracyZone {
                        start,
                        end,
                        generation,
                    }),
                )
            } else {
                (tracy::Span::inactive(), None)
            }
        } else {
            (tracy::Span::inactive(), None)
        };
        state.sessions[session].entries.push(Entry {
            zone,
            begin,
            tracy: tracy_ids,
        });
        ZoneStart { pool, begin, tracy }
    }

    /// Reads the timestamps of a Session whose recording the Gpu finished, and returns the
    /// Session to the free list.
    pub(crate) fn read_session(&self, session: usize) {
        let mut state = self.state.lock();
        self.read(&mut state, session, true);
    }

    /// Keeps a Session whose recording the Gpu may still run, so `poll` reads it once the Gpu
    /// wrote its timestamps.
    pub(crate) fn defer_session(&self, session: usize) {
        self.state.lock().waiting.push(session);
    }

    /// Reads every Session that a recording submitted outside a Device Frame, and keeps the ones
    /// the Gpu has not finished with.
    fn poll(&self, state: &mut State) {
        let waiting = std::mem::take(&mut state.waiting);
        for index in waiting {
            if !self.read(state, index, false) {
                state.waiting.push(index);
            }
        }
    }

    /// Reads the timestamps of one Session and returns it to the free list.
    ///
    /// Returns false, and keeps the Session, when the Gpu has not written the queries yet and
    /// `wait` is false.
    fn read(&self, state: &mut State, index: usize, wait: bool) -> bool {
        let State {
            zones,
            sessions,
            scratch,
            pending,
            tracy_pending,
            free,
            ..
        } = state;
        let session = &mut sessions[index];
        let written = session.written as usize;
        if written == 0 {
            free.push(index);
            return true;
        }
        scratch.clear();
        scratch.resize(written, 0);
        let mut flags = vk::QueryResultFlags::TYPE_64;
        if wait {
            flags |= vk::QueryResultFlags::WAIT;
        }
        // SAFETY: `session.pool` holds `capacity` timestamp queries of this device,
        // and `scratch` was resized to the `written` count, which `begin_zone` never
        // lets pass `capacity`. `TYPE_64` makes the driver write one `u64` per query,
        // which is the element type of `scratch`.
        let read = unsafe {
            self.device
                .raw()
                .get_query_pool_results(session.pool, 0, scratch, flags)
        };
        match read {
            Ok(()) => {}
            Err(vk::Result::NOT_READY) => return false,
            Err(error) => {
                crate::error::check(error).expect("query results are readable");
                return false;
            }
        }
        pending.clear();
        for entry in &session.entries {
            let begin_ticks = scratch[entry.begin as usize];
            let end_ticks = scratch[entry.begin as usize + 1];
            let ticks = end_ticks.wrapping_sub(begin_ticks) & self.timestamp_mask;
            match pending
                .iter_mut()
                .find(|(index, _)| *index == entry.zone.index())
            {
                Some((_, total)) => *total += ticks,
                None => pending.push((entry.zone.index(), ticks)),
            }
        }
        if self.tracy.is_active() && tracy::is_connected() {
            tracy_pending.clear();
            for entry in &session.entries {
                if let Some(zone) = entry.tracy {
                    tracy_pending.push((
                        scratch[entry.begin as usize],
                        zone.start,
                        zone.generation,
                    ));
                    tracy_pending.push((
                        scratch[entry.begin as usize + 1],
                        zone.end,
                        zone.generation,
                    ));
                }
            }
            tracy_pending.sort_unstable_by_key(|&(timestamp, query, _)| (timestamp, query));
            if let Some(&(timestamp, _, generation)) = tracy_pending.last() {
                self.tracy.sync(timestamp, generation);
            }
            for &(timestamp, query, generation) in tracy_pending.iter() {
                self.tracy.upload(query, timestamp, generation);
            }
        }
        for &(zone_index, ticks) in pending.iter() {
            let zone = &mut zones[zone_index];
            if zone.samples.len() == self.window {
                zone.samples.pop_front();
            }
            zone.samples.push_back(ticks);
        }
        free.push(index);
        true
    }
}

impl Drop for ProfilerInner {
    fn drop(&mut self) {
        let state = self.state.get_mut();
        let pools = state
            .sessions
            .iter()
            .map(|session| session.pool)
            .filter(|pool| *pool != vk::QueryPool::null())
            .collect();
        self.device.defer_profiler_resources(pools, Vec::new());
    }
}

impl Profiler {
    /// Names a Zone once. The same name returns the same handle.
    ///
    /// # Panics
    ///
    /// Panics when the Profiler already holds the most Zones a handle can name.
    pub fn zone(&self, name: &str) -> ZoneHandle {
        self.inner.zone(name)
    }

    /// Reads the finished recordings without waiting and returns the statistics of every Zone.
    ///
    /// The report holds only the Samples the Gpu already wrote, so it can be empty or shorter
    /// than the window while the Gpu has not caught up. Call it once per window of Frames.
    pub fn report(&self) -> ProfileReport {
        self.inner.report()
    }

    /// Reports whether `other` is this Profiler, rather than another one.
    pub(crate) fn same(&self, other: &Profiler) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    pub(crate) fn begin_session(&self) -> usize {
        self.inner.begin_session()
    }

    pub(crate) fn begin_zone(&self, session: usize, zone: ZoneHandle) -> ZoneStart {
        self.inner.begin_zone(session, zone)
    }

    pub(crate) fn read_session(&self, session: usize) {
        self.inner.read_session(session);
    }

    pub(crate) fn defer_session(&self, session: usize) {
        self.inner.defer_session(session);
    }
}

impl GraphicsDevice {
    /// Opens a Profiler on this Gpu.
    ///
    /// The Profiler owns the timestamp queries and the completion signals it needs, so the caller
    /// only names Zones and reads reports.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::FeatureNotPresent`] when the Gpu cannot write timestamps, and the
    /// mapped Vulkan error when a query pool or a semaphore cannot be created.
    pub fn create_profiler(self: &Arc<Self>, decl: ProfilerDecl) -> Result<Profiler, BackendError> {
        Ok(Profiler {
            inner: Arc::new(ProfilerInner::new(self.clone(), decl)?),
        })
    }
}

fn nanos(nanoseconds: f64) -> Duration {
    Duration::from_secs_f64(nanoseconds / 1e9)
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let position = fraction * (sorted.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let weight = position - lower as f64;
    sorted[lower] + (sorted[upper] - sorted[lower]) * weight
}

/// Measures the Gpu time of one Zone.
///
/// The scope writes the end timestamp of the Zone when it drops. It borrows the Resolver of its
/// recording, which outlives every Render Pass of that recording, so the scope can span them. The
/// scope must drop while the Command Buffer still records.
pub struct ZoneScope<'a> {
    resolver: &'a Resolver<'a>,
    pool: vk::QueryPool,
    end_query: u32,
    tracy: tracy::Span,
}

impl fmt::Debug for ZoneScope<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZoneScope")
            .field("end_query", &self.end_query)
            .finish_non_exhaustive()
    }
}

impl<'a> ZoneScope<'a> {
    pub(crate) fn new(
        resolver: &'a Resolver<'a>,
        pool: vk::QueryPool,
        end_query: u32,
        tracy: tracy::Span,
    ) -> Self {
        Self {
            resolver,
            pool,
            end_query,
            tracy,
        }
    }
}

impl Drop for ZoneScope<'_> {
    fn drop(&mut self) {
        self.resolver.end_zone(self.pool, self.end_query);
        self.tracy.end();
    }
}

/// Marks a span of recorded Gpu work for a graphics debugger.
///
/// The label ends the span when it drops. It does nothing unless the Vulkan Instance was opened
/// with debug reporting. It borrows the Resolver of its recording, which outlives every Render Pass
/// of that recording, so the label can span them. Drop labels in the reverse order they were
/// opened, so a graphics debugger nests them correctly.
pub struct Label<'a> {
    resolver: &'a Resolver<'a>,
}

impl fmt::Debug for Label<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Label").finish_non_exhaustive()
    }
}

impl<'a> Label<'a> {
    pub(crate) fn new(resolver: &'a Resolver<'a>) -> Self {
        Self { resolver }
    }
}

impl Drop for Label<'_> {
    fn drop(&mut self) {
        self.resolver.end_label();
    }
}
