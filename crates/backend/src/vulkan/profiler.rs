// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::VecDeque, fmt, time::Duration};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{
        GraphicsDevice, Resolver,
        session::{CHUNK, Session, ZONES_PER_SESSION, entry_has_span, entry_profiler, entry_zone},
        tracy,
    },
};

const DEFAULT_WINDOW: usize = 120;

/// The most Profilers one Gpu holds.
const PROFILER_LIMIT: usize = 1 << 31;

/// The name of one Zone a [`Profiler`] measures.
///
/// The handle names the Profiler that declared the Zone and the place of the Zone in that
/// Profiler, so it stays valid for as long as the Gpu lives. Pass it with its Profiler to
/// [`Resolver::profile`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ZoneHandle {
    profiler: u32,
    zone: u32,
}

impl ZoneHandle {
    fn new(profiler: Profiler, zone: u32) -> Self {
        Self {
            profiler: profiler.index(),
            zone,
        }
    }

    /// The place of this Zone in the table of its Profiler.
    #[must_use]
    pub(crate) fn index(self) -> u32 {
        self.zone
    }

    /// The Profiler that declared this Zone.
    #[must_use]
    pub(crate) fn profiler(self) -> Profiler {
        Profiler::new(self.profiler)
    }
}

/// Declares a [`Profiler`].
///
/// The window is the number of Samples a Zone keeps.
#[derive(Debug, Clone, Copy)]
pub struct ProfilerDecl {
    window: usize,
}

impl ProfilerDecl {
    /// A declaration with a window of 120 Samples.
    #[must_use]
    pub fn new() -> Self {
        Self {
            window: DEFAULT_WINDOW,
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
    ///
    /// A Zone the Gpu has not caught up with has no Sample yet, so a report read while a recording
    /// runs is shorter than the Zones that recording measures.
    pub zones: Vec<ZoneStats>,
}

/// Measures the Gpu time of Zones over a window of Samples.
///
/// A Profiler is the place of a Zone table in the tables of its Gpu, so it is [`Copy`] and names
/// its Zones without a reference. Open one with [`GraphicsDevice::create_profiler`], name Zones with
/// [`GraphicsDevice::zone`], and read the Samples with [`GraphicsDevice::profiler_report`]. A
/// Profiler lives as long as its Gpu and needs no destroy call.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Profiler(u32);

impl Profiler {
    fn new(index: u32) -> Self {
        Self(index)
    }

    /// The place of this Profiler in the tables of its Gpu.
    #[must_use]
    pub(crate) fn index(self) -> u32 {
        self.0
    }
}

/// The resolution of the timestamps the Gpu writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timestamps {
    /// The nanoseconds one tick takes.
    pub(crate) period: f64,
    /// The bits the Gpu keeps of a timestamp, and zero when it writes none.
    pub(crate) mask: u64,
}

impl Timestamps {
    /// Reads the timestamp resolution of `physical`, as its queue family `family` reports it.
    pub(crate) fn new(instance: &ash::Instance, physical: vk::PhysicalDevice, family: u32) -> Self {
        // SAFETY: `physical` is a Physical Gpu `instance` enumerated, and both outlive the call.
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        // SAFETY: as above, `physical` came from `instance` and both outlive the call.
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let valid_bits = families
            .get(family as usize)
            .map_or(0, |family| family.timestamp_valid_bits);
        let mask = if valid_bits >= 64 {
            u64::MAX
        } else if valid_bits == 0 {
            0
        } else {
            (1u64 << valid_bits) - 1
        };
        Self {
            period: f64::from(properties.limits.timestamp_period),
            mask,
        }
    }
}

/// The Zones one [`Profiler`] measures, and the window each of them keeps.
pub(crate) struct ProfilerInner {
    window: usize,
    period: f64,
    zones: Mutex<Vec<Zone>>,
}

struct Zone {
    name: String,
    samples: VecDeque<u64>,
}

impl ProfilerInner {
    pub(crate) fn new(window: usize, period: f64) -> Self {
        Self {
            window,
            period,
            zones: Mutex::new(Vec::new()),
        }
    }

    fn zone(&self, name: &str) -> u32 {
        let mut zones = self.zones.lock();
        if let Some(index) = zones.iter().position(|zone| zone.name == name) {
            return u32::try_from(index).expect("a Profiler names fewer than 2^32 Zones");
        }
        let index = u32::try_from(zones.len()).expect("a Profiler names fewer than 2^32 Zones");
        zones.push(Zone {
            name: name.to_owned(),
            samples: VecDeque::with_capacity(self.window),
        });
        index
    }

    fn push(&self, zone: u32, ticks: u64) {
        let mut zones = self.zones.lock();
        let zone = &mut zones[zone as usize];
        if zone.samples.len() == self.window {
            zone.samples.pop_front();
        }
        zone.samples.push_back(ticks);
    }

    fn span(
        &self,
        tracy: &tracy::Context,
        zone: u32,
        start: u16,
        end: u16,
        timestamp: impl FnOnce() -> Option<u64>,
    ) -> tracy::Span {
        let zones = self.zones.lock();
        tracy.span(&zones[zone as usize].name, start, end, timestamp)
    }

    fn report(&self, profiler: Profiler) -> ProfileReport {
        let zones = self.zones.lock();
        let mut stats = Vec::with_capacity(zones.len());
        for (index, zone) in zones.iter().enumerate() {
            if zone.samples.is_empty() {
                continue;
            }
            let mut sorted = zone
                .samples
                .iter()
                .map(|&ticks| ticks as f64 * self.period)
                .collect::<Vec<_>>();
            sorted.sort_by(|a, b| a.partial_cmp(b).expect("a timestamp is finite"));
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            stats.push(ZoneStats {
                handle: ZoneHandle::new(
                    profiler,
                    u32::try_from(index).expect("a Profiler names fewer than 2^32 Zones"),
                ),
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
        ProfileReport { zones: stats }
    }
}

impl GraphicsDevice {
    /// Opens a Profiler on this Gpu.
    ///
    /// # Errors
    ///
    /// [`BackendError::FeatureNotPresent`] when the Gpu cannot write timestamps.
    pub fn create_profiler(&self, decl: ProfilerDecl) -> Result<Profiler, BackendError> {
        if self.timestamps.mask == 0 {
            return Err(BackendError::FeatureNotPresent);
        }
        let mut profilers = self.profilers.write();
        assert!(
            profilers.len() < PROFILER_LIMIT,
            "a Gpu holds at most 2^31 - 1 Profilers"
        );
        let index = u32::try_from(profilers.len()).expect("a Gpu holds fewer than 2^32 Profilers");
        profilers.push(ProfilerInner::new(decl.window, self.timestamps.period));
        Ok(Profiler::new(index))
    }

    /// Names a Zone of `profiler`, and returns the handle that names it.
    ///
    /// The same name returns the same handle, and a handle stays valid for as long as the Gpu
    /// lives. Name every Zone before the recording that measures it starts, because a recording
    /// that reads the Zone table waits for the naming to finish.
    ///
    /// # Panics
    ///
    /// Panics when `profiler` belongs to another Gpu.
    pub fn zone(&self, profiler: Profiler, name: &str) -> ZoneHandle {
        let mut profilers = self.profilers.write();
        let inner = profilers
            .get_mut(profiler.index() as usize)
            .expect("the Profiler belongs to this Gpu");
        ZoneHandle::new(profiler, inner.zone(name))
    }

    /// Reads every finished recording without waiting, and returns the statistics of every Zone
    /// that has a Sample.
    ///
    /// The report holds only the Samples the Gpu already wrote, so it is empty or shorter than the
    /// window while the Gpu has not caught up. It never waits: a recording that has not finished
    /// stays with the Gpu and a later call reads it.
    ///
    /// # Panics
    ///
    /// Panics when `profiler` belongs to another Gpu.
    pub fn profiler_report(&self, profiler: Profiler) -> ProfileReport {
        self.drain_profiler_sessions();
        profiler_at(&self.profilers.read(), profiler).report(profiler)
    }

    /// Reads every Session a Submission handed to the Gpu, and keeps the ones it did not finish.
    pub(crate) fn drain_profiler_sessions(&self) {
        self.sessions.drain(|session| self.read_session(session));
    }

    /// The Tracy span of one Zone, which is inactive unless a Tracy client is connected.
    pub(crate) fn zone_span(
        &self,
        profiler: Profiler,
        zone: ZoneHandle,
        start: u16,
        end: u16,
    ) -> tracy::Span {
        if !self.tracy.is_active() || !tracy::is_connected() {
            return tracy::Span::inactive();
        }
        profiler_at(&self.profilers.read(), profiler).span(
            &self.tracy,
            zone.index(),
            start,
            end,
            || self.device_timestamp(),
        )
    }

    fn read_session(&self, session: &Session) -> bool {
        let written = session.written() as usize;
        if written == 0 {
            return true;
        }
        let mut ticks = [0u64; CHUNK as usize];
        // SAFETY: `session.pool()` holds `CHUNK` timestamp queries of this Gpu, `ticks` holds
        // `written` of them and `written` never passes `CHUNK`, and `TYPE_64` makes the
        // driver write one `u64` per query, which is the element type of `ticks`.
        let read = unsafe {
            self.device.get_query_pool_results(
                session.pool(),
                0,
                &mut ticks[..written],
                vk::QueryResultFlags::TYPE_64,
            )
        };
        match read {
            Ok(()) => {}
            Err(vk::Result::NOT_READY) => return false,
            Err(error) => {
                crate::error::check(error).expect("query results are readable");
                return false;
            }
        }
        let mut samples = ArrayVec::<(u32, u32, u64), ZONES_PER_SESSION>::new();
        for pair in 0..written / 2 {
            let entry = session.entry(pair);
            let elapsed = ticks[pair * 2 + 1].wrapping_sub(ticks[pair * 2]) & self.timestamps.mask;
            let profiler = entry_profiler(entry);
            let zone = entry_zone(entry);
            match samples
                .iter_mut()
                .find(|(owner, at, _)| *owner == profiler && *at == zone)
            {
                Some((_, _, total)) => *total += elapsed,
                None => samples.push((profiler, zone, elapsed)),
            }
        }
        {
            let profilers = self.profilers.read();
            for &(profiler, zone, ticks) in samples.iter() {
                profilers
                    .get(profiler as usize)
                    .expect("a Session names a live Profiler")
                    .push(zone, ticks);
            }
        }
        self.upload_spans(session, &ticks[..written], written);
        true
    }

    fn upload_spans(&self, session: &Session, ticks: &[u64], written: usize) {
        if !self.tracy.is_active() || !tracy::is_connected() {
            return;
        }
        let generation = session.generation();
        let mut spans = ArrayVec::<(u64, u16), { CHUNK as usize }>::new();
        for pair in 0..written / 2 {
            if !entry_has_span(session.entry(pair)) {
                continue;
            }
            let start = session.id((pair * 2) as u32);
            spans.push((ticks[pair * 2], start));
            spans.push((ticks[pair * 2 + 1], start + 1));
        }
        spans.sort_unstable_by_key(|&(timestamp, query)| (timestamp, query));
        if let Some(&(timestamp, _)) = spans.last() {
            self.tracy
                .sync(timestamp, generation, self.device_timestamp());
        }
        for &(timestamp, query) in spans.iter() {
            self.tracy.upload(query, timestamp, generation);
        }
    }
}

/// The table entry that `profiler` names.
fn profiler_at(profilers: &[ProfilerInner], profiler: Profiler) -> &ProfilerInner {
    profilers
        .get(profiler.index() as usize)
        .expect("the Profiler belongs to this Gpu")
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
