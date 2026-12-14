// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Profiler: the Zones it measures, the window of Samples it keeps, and the report
//! it reads without waiting on the Gpu.

use std::sync::atomic::{AtomicUsize, Ordering};

use backend::{BufferHandle, ProfileReport, ProfilerDecl, Queue, Resolver, ZoneHandle, vk};

use crate::{
    context::{Ctx, buffer_barrier, copy_buffer},
    tests::expect_panic,
};

const SIZE: usize = 256 * 1024;

fn pattern() -> Vec<u8> {
    (0..SIZE).map(|index| (index * 37 + 11) as u8).collect()
}

/// Records the copy of the whole of `src` into `dst`, ordered after every earlier copy.
fn copy(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    src: BufferHandle,
    dst: BufferHandle,
) {
    let target = resolver
        .buffer(dst)
        .expect("the destination Buffer is live");
    buffer_barrier(resolver, command_buffer, target, SIZE as u64);
    copy_buffer(resolver, command_buffer, src, dst, SIZE as u64);
}

fn stats(report: &ProfileReport, zone: ZoneHandle) -> &backend::ZoneStats {
    report
        .zones
        .iter()
        .find(|stats| stats.handle == zone)
        .expect("the Zone has a Sample")
}

pub fn profiler_measures_zone(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(8))
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    for _ in 0..4 {
        context.run(move |command_buffer, resolver| {
            let _scope = resolver.profile(profiler, zone);
            copy(resolver, command_buffer, src, dst);
        });
    }
    let report = context.device.profiler_report(profiler);
    let stats = stats(&report, zone);
    assert_eq!(
        stats.samples, 4,
        "a Zone must collect one Sample per recording"
    );
    assert!(
        stats.min <= stats.q1 && stats.q1 <= stats.median && stats.median <= stats.q3,
        "the quartiles must be ordered"
    );
    assert!(
        stats.q3 <= stats.max,
        "the maximum must not be below the third quartile"
    );
    assert!(
        stats.min <= stats.mean && stats.mean <= stats.max,
        "the mean must lie between the shortest and the longest Sample"
    );
    assert_eq!(
        stats.name, "copy",
        "the statistics must carry the name the Zone was declared with"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_window_bounds_samples(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(2))
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    for _ in 0..5 {
        context.run(move |command_buffer, resolver| {
            let _scope = resolver.profile(profiler, zone);
            copy(resolver, command_buffer, src, dst);
        });
    }
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        stats(&report, zone).samples,
        2,
        "a window of two must keep two Samples"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_reports_nothing_before_work(context: &Ctx<'_>) {
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    context.device.zone(profiler, "copy");
    let report = context.device.profiler_report(profiler);
    assert!(
        report.zones.is_empty(),
        "a Zone with no Sample must not appear in the report"
    );
}

pub fn profiler_zone_names_are_interned(context: &Ctx<'_>) {
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    assert_eq!(
        context.device.zone(profiler, "copy"),
        context.device.zone(profiler, "copy"),
        "the same name must return the same Zone handle"
    );
    assert_ne!(
        context.device.zone(profiler, "copy"),
        context.device.zone(profiler, "other"),
        "different names must return different Zone handles"
    );
}

pub fn profiler_repeated_zone_sums_one_sample(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    context.run(move |command_buffer, resolver| {
        {
            let _scope = resolver.profile(profiler, zone);
            copy(resolver, command_buffer, src, dst);
        }
        copy(resolver, command_buffer, src, dst);
    });
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        stats(&report, zone).samples,
        1,
        "a Zone opened twice in one recording must sum its durations into one Sample"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_zone_from_another_profiler_panics(context: &Ctx<'_>) {
    let first = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let second = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(first, "copy");
    expect_panic(
        "profile with a Zone handle from another Profiler",
        "the Zone handle belongs to another Profiler",
        || {
            context.run(move |_, resolver| {
                let _scope = resolver.profile(second, zone);
            });
        },
    );
}

pub fn profiler_multiple_profilers_in_one_recording(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let first = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let second = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let a = context.device.zone(first, "copy");
    let b = context.device.zone(second, "copy");
    context.run(move |command_buffer, resolver| {
        let _a = resolver.profile(first, a);
        let _b = resolver.profile(second, b);
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.device.profiler_report(first).zones.len(),
        1,
        "the first Profiler must measure its Zone"
    );
    assert_eq!(
        context.device.profiler_report(second).zones.len(),
        1,
        "the second Profiler must measure its Zone in the same recording"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_measures_recorded_copy(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    context.run(move |command_buffer, resolver| {
        let _scope = resolver.profile(profiler, zone);
        copy(resolver, command_buffer, src, dst);
    });
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        stats(&report, zone).samples,
        1,
        "a Zone a Frame records must be measured"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_measures_submitted_copy(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(4))
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    for _ in 0..3 {
        let (sync, point) = context.sync_point();
        let done = point.bump();
        context
            .device
            .submit(
                Queue::Main,
                &[],
                &[done],
                move |command_buffer, resolver| {
                    let _scope = resolver.profile(profiler, zone);
                    copy(resolver, command_buffer, src, dst);
                },
            )
            .expect("the Submission is recorded");
        context
            .device
            .wait_sync(done)
            .expect("the Gpu reaches the Sync Point");
        context.device.destroy_sync(sync);
    }
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        stats(&report, zone).samples,
        3,
        "a Zone a Submission outside a Frame records must be measured"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_measures_more_zones_than_a_session(context: &Ctx<'_>) {
    const ZONES: usize = 40;
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zones = (0..ZONES)
        .map(|index| context.device.zone(profiler, &format!("zone{index}")))
        .collect::<Vec<_>>();
    context.run(move |command_buffer, resolver| {
        for &zone in &zones {
            let _scope = resolver.profile(profiler, zone);
            copy(resolver, command_buffer, src, dst);
        }
    });
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        report.zones.len(),
        ZONES,
        "one recording must measure more Zones than one Session holds"
    );
    for stats in &report.zones {
        assert_eq!(
            stats.samples, 1,
            "every Zone of the recording must hold one Sample, and {} holds {}",
            stats.name, stats.samples
        );
    }
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_reuses_sessions_across_recordings(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(4))
        .expect("the Gpu writes timestamps");
    let zone = context.device.zone(profiler, "copy");
    for _ in 0..24 {
        context.run(move |command_buffer, resolver| {
            let _scope = resolver.profile(profiler, zone);
            copy(resolver, command_buffer, src, dst);
        });
    }
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        stats(&report, zone).samples,
        4,
        "recordings past the Sessions of the Gpu must reuse them and fill the window"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn profiler_statistics_are_consistent(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(8))
        .expect("the Gpu writes timestamps");
    let small = context.device.zone(profiler, "small");
    let large = context.device.zone(profiler, "large");
    for _ in 0..3 {
        context.run(move |command_buffer, resolver| {
            {
                let _scope = resolver.profile(profiler, small);
                copy(resolver, command_buffer, src, dst);
            }
            {
                let _scope = resolver.profile(profiler, large);
                for _ in 0..4 {
                    copy(resolver, command_buffer, src, dst);
                }
            }
        });
    }
    let report = context.device.profiler_report(profiler);
    assert_eq!(
        report
            .zones
            .iter()
            .map(|stats| stats.name.as_str())
            .collect::<Vec<_>>(),
        ["small", "large"],
        "the report must list the Zones in the order they were declared"
    );
    for stats in &report.zones {
        assert_eq!(
            stats.samples, 3,
            "each recording must add one Sample to the Zone {}, so three recordings hold three",
            stats.name
        );
        assert!(
            stats.min <= stats.mean && stats.mean <= stats.max,
            "the mean of {} must lie between its shortest and its longest Sample",
            stats.name
        );
        assert!(
            stats.min <= stats.q1 && stats.q3 <= stats.max,
            "the quartiles of {} must lie between its shortest and its longest Sample",
            stats.name
        );
    }
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

static ALLOCATIONS_BEFORE: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS_AFTER: AtomicUsize = AtomicUsize::new(0);

pub fn profiler_records_without_allocating(context: &Ctx<'_>) {
    const ZONES: usize = 64;
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zones = (0..ZONES)
        .map(|index| context.device.zone(profiler, &format!("zone{index}")))
        .collect::<Vec<_>>();
    let counted = crate::allocations();
    let probe = vec![0u8; 16];
    assert!(
        crate::allocations() > counted,
        "the allocation counter must count an allocation, or the measurement below proves nothing"
    );
    drop(probe);
    context.run(move |_, resolver| {
        ALLOCATIONS_BEFORE.store(crate::allocations(), Ordering::Relaxed);
        for &zone in &zones {
            let _scope = resolver.profile(profiler, zone);
        }
        ALLOCATIONS_AFTER.store(crate::allocations(), Ordering::Relaxed);
    });
    assert_eq!(
        ALLOCATIONS_AFTER.load(Ordering::Relaxed),
        ALLOCATIONS_BEFORE.load(Ordering::Relaxed),
        "measuring {ZONES} Zones must not allocate, because a Frame records it"
    );
}

pub fn profiler_decl_panics(_context: &Ctx<'_>) {
    expect_panic("a window of zero Samples", "at least one Sample", || {
        let _ = ProfilerDecl::new().window(0);
    });
}

pub fn profiler_label_marks_without_a_profiler(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.run(move |command_buffer, resolver| {
        let _label = resolver.label("copy");
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a Label must not change the work the recording runs"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}
