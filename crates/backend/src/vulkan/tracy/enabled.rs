// SPDX-License-Identifier: GPL-3.0-or-later

//! The Tracy integration a build with the feature uses.

use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering},
};

use parking_lot::Mutex;
use tracy_client::{Client, GpuContext, GpuContextType};

static CLIENT: OnceLock<Client> = OnceLock::new();

pub(crate) fn start() {
    CLIENT.get_or_init(Client::start);
}

pub(crate) fn frame_mark() {
    if let Some(client) = Client::running() {
        client.frame_mark();
    }
}

pub(crate) fn is_connected() -> bool {
    Client::is_connected()
}

/// A Gpu context Tracy draws Zones on.
#[derive(Clone)]
pub(crate) struct Context {
    inner: Option<Arc<Inner>>,
}

struct Inner {
    period: f32,
    context: Mutex<Option<GpuContext>>,
    generation: AtomicU64,
    last_sync: AtomicU64,
}

impl Context {
    /// Opens a Tracy context that reports Gpu time in ticks of `period` nanoseconds, with room
    /// for `query_ids` query ids.
    pub(crate) fn new(period: f64, query_ids: u64) -> Self {
        if query_ids > u64::from(u16::MAX) + 1 {
            log::warn!(
                "Tracy reports at most 65536 Gpu query ids, so the Gpu reports no Zones to Tracy"
            );
            return Self { inner: None };
        }
        Self {
            inner: Some(Arc::new(Inner {
                period: period as f32,
                context: Mutex::new(None),
                generation: AtomicU64::new(0),
                last_sync: AtomicU64::new(0),
            })),
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.inner.is_some()
    }

    /// Begins the span of one Zone, and reads `timestamp` only when the context has to be opened.
    pub(crate) fn span(
        &self,
        name: &str,
        start: u16,
        end: u16,
        timestamp: impl FnOnce() -> Option<u64>,
    ) -> Span {
        let Some(inner) = &self.inner else {
            return Span::inactive();
        };
        let Some(generation) = inner.begin(name, start, timestamp) else {
            return Span::inactive();
        };
        Span {
            inner: Some(Arc::clone(inner)),
            generation,
            end,
        }
    }

    pub(crate) fn sync(&self, fallback: u64, generation: u64, timestamp: Option<u64>) {
        if let Some(inner) = &self.inner {
            inner.sync(fallback, generation, timestamp);
        }
    }

    pub(crate) fn upload(&self, query: u16, timestamp: u64, generation: u64) {
        if let Some(inner) = &self.inner {
            inner.upload(query, timestamp, generation);
        }
    }
}

impl Inner {
    fn begin(
        &self,
        name: &str,
        start: u16,
        timestamp: impl FnOnce() -> Option<u64>,
    ) -> Option<u64> {
        let mut context = self.context.lock();
        if !self.connection(&mut context) {
            return None;
        }
        if context.is_none() {
            let client = Client::running()?;
            let timestamp = timestamp();
            let created = client
                .new_gpu_context(
                    Some("Vulkan"),
                    GpuContextType::Vulkan,
                    timestamp.unwrap_or(0) as i64,
                    self.period,
                )
                .ok()?;
            *context = Some(created);
            self.generation.fetch_add(1, Ordering::Relaxed);
            if let Some(timestamp) = timestamp {
                self.last_sync.store(timestamp, Ordering::Relaxed);
            }
        }
        context
            .as_ref()?
            .begin_span_alloc(name, "gpu", "backend", 0, start);
        Some(self.generation.load(Ordering::Relaxed))
    }

    fn sync(&self, fallback: u64, generation: u64, timestamp: Option<u64>) {
        let mut context = self.context.lock();
        if !self.connection(&mut context) {
            return;
        }
        if self.generation.load(Ordering::Relaxed) != generation {
            return;
        }
        let last = self.last_sync.load(Ordering::Relaxed);
        let elapsed = fallback.saturating_sub(last) as f64 * f64::from(self.period);
        if last != 0 && elapsed < 1_000_000_000.0 {
            return;
        }
        let timestamp = timestamp.unwrap_or(fallback);
        if let Some(context) = context.as_ref() {
            context.sync_gpu_time(timestamp as i64);
            self.last_sync.store(timestamp, Ordering::Relaxed);
        }
    }

    fn upload(&self, query: u16, timestamp: u64, generation: u64) {
        let mut context = self.context.lock();
        if !self.connection(&mut context) {
            return;
        }
        if self.generation.load(Ordering::Relaxed) != generation {
            return;
        }
        if let Some(context) = context.as_ref() {
            context.upload_gpu_timestamp(query, timestamp as i64);
        }
    }

    fn end(&self, span: &Span) {
        let mut context = self.context.lock();
        if !self.connection(&mut context) {
            return;
        }
        if self.generation.load(Ordering::Relaxed) != span.generation {
            return;
        }
        if let Some(context) = context.as_ref() {
            context.end_span(span.end);
        }
    }

    fn connection(&self, context: &mut Option<GpuContext>) -> bool {
        if is_connected() {
            return true;
        }
        if context.take().is_some() {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
        false
    }
}

/// One Zone Tracy draws.
#[derive(Clone)]
pub(crate) struct Span {
    inner: Option<Arc<Inner>>,
    generation: u64,
    end: u16,
}

impl Span {
    pub(crate) fn inactive() -> Self {
        Self {
            inner: None,
            generation: 0,
            end: 0,
        }
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_active(&self) -> bool {
        self.inner.is_some()
    }

    pub(crate) fn end(&self) {
        if let Some(inner) = &self.inner {
            inner.end(self);
        }
    }
}
