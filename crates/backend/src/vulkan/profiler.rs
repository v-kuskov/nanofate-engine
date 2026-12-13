// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::VecDeque,
    ffi::CString,
    fmt,
    marker::PhantomData,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};

use ash::vk;
use containers::{Handle, decl_handle};
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{
        GraphicsDevice, tracy,
        wrapper::{QueryPoolWrapper, TimelineSemaphoreWrapper},
    },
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
    /// A recording that finds no free session is not measured.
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
    pub recordings_unmeasured: u64,
    /// How many Zones did not fit in their recording, since the Profiler was created.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionState {
    Free,
    Recording,
    Submitted,
    Dead,
}

struct Session {
    pool: vk::QueryPool,
    semaphore: vk::Semaphore,
    capacity: u32,
    state: SessionState,
    entries: Vec<Entry>,
    written: u32,
    armed: u64,
    submitted: u64,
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
        let pools = (0..decl.sessions)
            .map(|_| QueryPoolWrapper::new(raw, &info))
            .collect::<Result<Vec<_>, _>>()?;
        let semaphores = (0..decl.sessions)
            .map(|_| TimelineSemaphoreWrapper::new(raw))
            .collect::<Result<Vec<_>, _>>()?;
        let sessions = pools
            .into_iter()
            .zip(semaphores)
            .map(|(pool, semaphore)| Session {
                pool: pool.take(),
                semaphore: semaphore.take(),
                capacity,
                state: SessionState::Free,
                entries: Vec::with_capacity(decl.zones),
                written: 0,
                armed: 0,
                submitted: 0,
            })
            .collect();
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
                sessions,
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

    pub(crate) fn begin_session(&self) -> Option<usize> {
        let mut state = self.state.lock();
        self.poll(&mut state);
        let index = state
            .sessions
            .iter()
            .position(|session| session.state == SessionState::Free);
        let Some(index) = index else {
            state.recordings_unmeasured += 1;
            return None;
        };
        let session = &mut state.sessions[index];
        // SAFETY: `session.pool` is a query pool `QueryPoolWrapper::new` created on this device
        // with `capacity` timestamp queries, and it is reset over that whole range. The session is
        // `Free`, so the recording that last used the pool was already read or abandoned, and the
        // Gpu was opened with the `host_query_reset` feature, which is what lets the host reset a
        // pool.
        unsafe {
            self.device
                .raw()
                .reset_query_pool(session.pool, 0, session.capacity)
        };
        session.entries.clear();
        session.written = 0;
        session.state = SessionState::Recording;
        Some(index)
    }

    pub(crate) fn begin_zone(&self, session: usize, zone: ZoneHandle) -> Option<ZoneStart> {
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
        if state.sessions[session].written >= state.sessions[session].capacity {
            state.zones_unmeasured += 1;
            return None;
        }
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
        Some(ZoneStart { pool, begin, tracy })
    }

    pub(crate) fn arm_session(&self, session: usize) -> (vk::Semaphore, u64) {
        let mut state = self.state.lock();
        let session = &mut state.sessions[session];
        session.armed += 1;
        (session.semaphore, session.armed)
    }

    pub(crate) fn commit_session(&self, session: usize, value: u64) {
        let mut state = self.state.lock();
        let session = &mut state.sessions[session];
        session.submitted = value;
        session.state = SessionState::Submitted;
    }

    pub(crate) fn abandon_session(&self, session: usize) {
        let mut state = self.state.lock();
        state.sessions[session].state = SessionState::Free;
    }

    pub(crate) fn fail_session(&self, session: usize) {
        let (pool, semaphore) = {
            let mut state = self.state.lock();
            let session = &mut state.sessions[session];
            if session.state == SessionState::Dead {
                return;
            }
            session.state = SessionState::Dead;
            (
                std::mem::replace(&mut session.pool, vk::QueryPool::null()),
                std::mem::replace(&mut session.semaphore, vk::Semaphore::null()),
            )
        };
        self.device
            .defer_profiler_resources(vec![pool], vec![semaphore]);
    }

    fn poll(&self, state: &mut State) {
        let State {
            zones,
            sessions,
            scratch,
            pending,
            tracy_pending,
            ..
        } = state;
        for session in sessions.iter_mut() {
            if session.state != SessionState::Submitted {
                continue;
            }
            // SAFETY: `session.semaphore` is a timeline semaphore
            // `TimelineSemaphoreWrapper::new` created on this device, and the session is
            // `Submitted`, so the semaphore is still held by it and has not been queued for
            // destruction.
            let reached = unsafe {
                self.device
                    .raw()
                    .get_semaphore_counter_value(session.semaphore)
            };
            let reached = match reached {
                Ok(value) => value,
                Err(vk::Result::NOT_READY) => continue,
                Err(error) => {
                    crate::error::check(error).expect("a Sync value is readable");
                    continue;
                }
            };
            if reached < session.submitted {
                continue;
            }
            let written = session.written as usize;
            if written > 0 {
                scratch.clear();
                scratch.resize(written, 0);
                // SAFETY: `session.pool` holds `capacity` timestamp queries of this device,
                // and `scratch` was resized to the `written` count, which `begin_zone` never
                // lets pass `capacity`. `TYPE_64` makes the driver write one `u64` per query,
                // which is the element type of `scratch`.
                let read = unsafe {
                    self.device.raw().get_query_pool_results(
                        session.pool,
                        0,
                        scratch,
                        vk::QueryResultFlags::TYPE_64,
                    )
                };
                match read {
                    Ok(()) => {}
                    Err(vk::Result::NOT_READY) => continue,
                    Err(error) => {
                        crate::error::check(error).expect("query results are readable");
                        continue;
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
                for &(index, ticks) in pending.iter() {
                    let zone = &mut zones[index];
                    if zone.samples.len() == self.window {
                        zone.samples.pop_front();
                    }
                    zone.samples.push_back(ticks);
                }
            }
            session.state = SessionState::Free;
        }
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
        let semaphores = state
            .sessions
            .iter()
            .map(|session| session.semaphore)
            .filter(|semaphore| *semaphore != vk::Semaphore::null())
            .collect();
        self.device.defer_profiler_resources(pools, semaphores);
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

    pub(crate) fn begin_session(&self) -> Option<usize> {
        self.inner.begin_session()
    }

    pub(crate) fn begin_zone(&self, session: usize, zone: ZoneHandle) -> Option<ZoneStart> {
        self.inner.begin_zone(session, zone)
    }

    pub(crate) fn arm_session(&self, session: usize) -> (vk::Semaphore, u64) {
        self.inner.arm_session(session)
    }

    pub(crate) fn commit_session(&self, session: usize, value: u64) {
        self.inner.commit_session(session, value)
    }

    pub(crate) fn abandon_session(&self, session: usize) {
        self.inner.abandon_session(session)
    }

    pub(crate) fn fail_session(&self, session: usize) {
        self.inner.fail_session(session)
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

/// One recording of a Command Buffer, shared by the Zones and Labels it holds open.
pub(crate) struct Recording<'a> {
    device: &'a ash::Device,
    command_buffer: vk::CommandBuffer,
    debug_utils: Option<&'a ash::ext::debug_utils::Device>,
    epoch: AtomicU64,
    sessions: Mutex<Vec<(Profiler, usize)>>,
    open: Mutex<Vec<OpenZone>>,
    labels: AtomicU32,
}

struct OpenZone {
    pool: vk::QueryPool,
    end_query: u32,
    tracy: tracy::Span,
}

impl<'a> Recording<'a> {
    pub(crate) fn new(device: &'a GraphicsDevice, command_buffer: vk::CommandBuffer) -> Self {
        Self {
            device: device.raw(),
            command_buffer,
            debug_utils: device.debug_utils(),
            epoch: AtomicU64::new(0),
            sessions: Mutex::new(Vec::new()),
            open: Mutex::new(Vec::new()),
            labels: AtomicU32::new(0),
        }
    }

    pub(crate) fn device(&self) -> &'a ash::Device {
        self.device
    }

    pub(crate) fn command_buffer(&self) -> vk::CommandBuffer {
        self.command_buffer
    }

    pub(crate) fn debug_utils(&self) -> Option<&'a ash::ext::debug_utils::Device> {
        self.debug_utils
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Relaxed)
    }

    pub(crate) fn session_for(&self, profiler: &Profiler) -> Option<usize> {
        self.sessions
            .lock()
            .iter()
            .find(|(candidate, _)| Arc::ptr_eq(&candidate.inner, &profiler.inner))
            .map(|(_, session)| *session)
    }

    pub(crate) fn add_session(&self, profiler: &Profiler, session: usize) {
        self.sessions.lock().push((profiler.clone(), session));
    }

    pub(crate) fn sessions(&self) -> Vec<(Profiler, usize)> {
        self.sessions.lock().clone()
    }

    pub(crate) fn open_zone(&self, pool: vk::QueryPool, end_query: u32, tracy: tracy::Span) {
        self.open.lock().push(OpenZone {
            pool,
            end_query,
            tracy,
        });
    }

    pub(crate) fn close_zone(&self, pool: vk::QueryPool, end_query: u32) {
        self.open
            .lock()
            .retain(|zone| zone.pool != pool || zone.end_query != end_query);
    }

    pub(crate) fn open_label(&self, name: &str) {
        let Some(debug_utils) = self.debug_utils else {
            return;
        };
        let name = CString::new(name).expect("a Label name has no nul byte");
        let label = vk::DebugUtilsLabelEXT::default().label_name(&name);
        // SAFETY: `debug_utils` is the device-level debug loader of the device the command
        // buffer came from, and the command buffer is still recording, because a Label lives
        // inside the recording it opened. `label` borrows `name`, a local of this function,
        // so the string it points at outlives the call.
        unsafe {
            debug_utils.cmd_begin_debug_utils_label(self.command_buffer, &label);
        }
        self.labels.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn close_label(&self) {
        self.labels.fetch_sub(1, Ordering::Relaxed);
    }

    pub(crate) fn close(&self) {
        for zone in self.open.lock().drain(..) {
            // SAFETY: `self.command_buffer` was allocated from `self.device` and is in the
            // recording state, because `close` runs before the recording is submitted.
            // `zone.pool` is a query pool of the device, and `zone.end_query` is the end query of
            // the zone that opened it, which `begin_zone` keeps inside the pool's capacity.
            unsafe {
                self.device.cmd_write_timestamp2(
                    self.command_buffer,
                    vk::PipelineStageFlags2::ALL_COMMANDS,
                    zone.pool,
                    zone.end_query,
                )
            };
            zone.tracy.end();
        }
        if let Some(debug_utils) = self.debug_utils {
            for _ in 0..self.labels.swap(0, Ordering::Relaxed) {
                // SAFETY: `debug_utils` is the device-level debug loader of the device the
                // command buffer came from, and the command buffer is still recording. The count
                // was raised once per `cmd_begin_debug_utils_label` recorded into this buffer, so
                // this closes exactly the labels that are open, in the reverse order they were
                // opened.
                unsafe { debug_utils.cmd_end_debug_utils_label(self.command_buffer) };
            }
        }
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn abandon(&self) {
        for zone in self.open.lock().drain(..) {
            zone.tracy.end();
        }
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }
}

/// Measures the Gpu time of one Zone.
///
/// The scope closes the Zone when it drops. It does not borrow the recording, so it can span
/// Render Passes. A scope that drops after its recording was submitted does nothing.
pub struct ZoneScope<'a> {
    recording: Arc<Recording<'a>>,
    pool: vk::QueryPool,
    end_query: u32,
    tracy: tracy::Span,
    epoch: u64,
    active: bool,
    marker: PhantomData<*const ()>,
}

impl fmt::Debug for ZoneScope<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZoneScope")
            .field("end_query", &self.end_query)
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}

impl<'a> ZoneScope<'a> {
    pub(crate) fn new(
        recording: Arc<Recording<'a>>,
        pool: vk::QueryPool,
        end_query: u32,
        tracy: tracy::Span,
    ) -> Self {
        let epoch = recording.epoch();
        Self {
            recording,
            pool,
            end_query,
            tracy,
            epoch,
            active: true,
            marker: PhantomData,
        }
    }

    pub(crate) fn inactive(recording: Arc<Recording<'a>>) -> Self {
        let epoch = recording.epoch();
        Self {
            recording,
            pool: vk::QueryPool::null(),
            end_query: 0,
            tracy: tracy::Span::inactive(),
            epoch,
            active: false,
            marker: PhantomData,
        }
    }
}

impl Drop for ZoneScope<'_> {
    fn drop(&mut self) {
        if !self.active || self.recording.epoch() != self.epoch {
            return;
        }
        // SAFETY: the scope was handed the query pool and the end query of the zone it measures,
        // both kept inside the pool's capacity by `ProfilerInner::begin_zone`, and the command
        // buffer belongs to the device of the recording. The epoch check above returns early once
        // the recording closed or was submitted, so the command buffer is still recording here.
        unsafe {
            self.recording.device().cmd_write_timestamp2(
                self.recording.command_buffer(),
                vk::PipelineStageFlags2::ALL_COMMANDS,
                self.pool,
                self.end_query,
            )
        };
        self.recording.close_zone(self.pool, self.end_query);
        self.tracy.end();
    }
}

/// Marks a span of recorded Gpu work for a graphics debugger.
///
/// The label does nothing unless the Vulkan Instance was opened with debug reporting. It does not
/// borrow the recording, so it can span Render Passes. Drop labels in the reverse order they were
/// opened, so a graphics debugger nests them correctly.
pub struct Label<'a> {
    recording: Option<Arc<Recording<'a>>>,
    epoch: u64,
    marker: PhantomData<*const ()>,
}

impl fmt::Debug for Label<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Label")
            .field("epoch", &self.epoch)
            .field("active", &self.recording.is_some())
            .finish_non_exhaustive()
    }
}

impl<'a> Label<'a> {
    pub(crate) fn new(recording: Arc<Recording<'a>>, name: &str) -> Self {
        recording.open_label(name);
        let epoch = recording.epoch();
        Self {
            recording: Some(recording),
            epoch,
            marker: PhantomData,
        }
    }

    pub(crate) fn inactive() -> Self {
        Self {
            recording: None,
            epoch: 0,
            marker: PhantomData,
        }
    }
}

impl Drop for Label<'_> {
    fn drop(&mut self) {
        let Some(recording) = &self.recording else {
            return;
        };
        if recording.epoch() != self.epoch {
            return;
        }
        if let Some(debug_utils) = recording.debug_utils() {
            // SAFETY: `debug_utils` is the debug loader of the device the command buffer came
            // from, and the epoch check above returned early if the recording closed or was
            // submitted, so the command buffer is still recording. Every `Label` closes one label
            // that `CommandBuffer::label` opened on the same recording.
            unsafe { debug_utils.cmd_end_debug_utils_label(recording.command_buffer()) };
            recording.close_label();
        }
    }
}
