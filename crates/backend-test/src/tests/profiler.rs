// SPDX-License-Identifier: GPL-3.0-or-later

use backend::{Barrier, BufferAccess, BufferCopy, BufferSlice, ProfilerDecl, Queue};

use crate::{context::Ctx, tests::expect_panic};

const SIZE: usize = 256 * 1024;

fn pattern() -> Vec<u8> {
    (0..SIZE).map(|index| (index * 37 + 11) as u8).collect()
}

fn region() -> BufferCopy {
    BufferCopy {
        src_offset: 0,
        dst_offset: 0,
        size: SIZE as u64,
    }
}

fn stats(report: &backend::ProfileReport, zone: backend::ZoneHandle) -> &backend::ZoneStats {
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
    let zone = profiler.zone("copy");
    for _ in 0..4 {
        context.run(|command_buffer| {
            let _scope = command_buffer.profile(&profiler, zone);
            command_buffer
                .copy_buffer_to_buffer(src, dst, &[region()])
                .expect("the copy records");
        });
    }
    let report = profiler.report();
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
    context.pump();
}

pub fn profiler_window_bounds_samples(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(2))
        .expect("the Gpu writes timestamps");
    let zone = profiler.zone("copy");
    for _ in 0..5 {
        context.run(|command_buffer| {
            let _scope = command_buffer.profile(&profiler, zone);
            command_buffer
                .copy_buffer_to_buffer(src, dst, &[region()])
                .expect("the copy records");
        });
    }
    let report = profiler.report();
    assert_eq!(
        stats(&report, zone).samples,
        2,
        "a window of two must keep two Samples"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}

pub fn profiler_reports_nothing_before_work(context: &Ctx<'_>) {
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    profiler.zone("copy");
    let report = profiler.report();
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
        profiler.zone("copy"),
        profiler.zone("copy"),
        "the same name must return the same Zone handle"
    );
    assert_ne!(
        profiler.zone("copy"),
        profiler.zone("other"),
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
    let zone = profiler.zone("copy");
    context.run(|command_buffer| {
        {
            let _scope = command_buffer.profile(&profiler, zone);
            command_buffer
                .copy_buffer_to_buffer(src, dst, &[region()])
                .expect("the copy records");
        }
        command_buffer
            .barrier(&[Barrier::buffer(
                BufferSlice::whole(dst, SIZE as u32),
                BufferAccess::TransferWrite,
                BufferAccess::TransferWrite,
            )])
            .expect("the second copy waits for the first");
        {
            let _scope = command_buffer.profile(&profiler, zone);
            command_buffer
                .copy_buffer_to_buffer(src, dst, &[region()])
                .expect("the copy records");
        }
    });
    let report = profiler.report();
    assert_eq!(
        stats(&report, zone).samples,
        1,
        "a Zone opened twice in one recording must sum its durations into one Sample"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}

pub fn profiler_leaked_scope_closes_at_submit(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = profiler.zone("copy");
    context.run(|command_buffer| {
        let scope = command_buffer.profile(&profiler, zone);
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("the copy records");
        #[allow(
            clippy::disallowed_methods,
            reason = "the test is about a Scope that never drops, so forgetting it is the case \
                      under test rather than a leak"
        )]
        std::mem::forget(scope);
    });
    let report = profiler.report();
    assert_eq!(
        stats(&report, zone).samples,
        1,
        "a Zone whose scope leaked must still close when the recording is submitted"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}

pub fn profiler_abandoned_recording_is_not_measured(context: &Ctx<'_>) {
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = profiler.zone("copy");
    {
        let command_buffer = context
            .device
            .command_buffer()
            .expect("a Command Buffer opens");
        let _scope = command_buffer.profile(&profiler, zone);
    }
    context.pump();
    let report = profiler.report();
    assert!(
        report.zones.iter().all(|stats| stats.handle != zone),
        "a recording dropped without a submission must not produce a Sample"
    );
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
    let zone = first.zone("copy");
    expect_panic(
        "profile with a Zone handle from another Profiler",
        "the Zone handle belongs to another Profiler",
        || {
            context.run(|command_buffer| {
                let _scope = command_buffer.profile(&second, zone);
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
    let a = first.zone("copy");
    let b = second.zone("copy");
    context.run(|command_buffer| {
        let _a = command_buffer.profile(&first, a);
        let _b = command_buffer.profile(&second, b);
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("the copy records");
    });
    assert_eq!(
        first.report().zones.len(),
        1,
        "the first Profiler must measure its Zone"
    );
    assert_eq!(
        second.report().zones.len(),
        1,
        "the second Profiler must measure its Zone in the same recording"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}

pub fn profiler_measures_transfer_queue(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new())
        .expect("the Gpu writes timestamps");
    let zone = profiler.zone("copy");
    context.run_on(Queue::Transfer, |command_buffer| {
        let _scope = command_buffer.profile(&profiler, zone);
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("the copy records");
    });
    let report = profiler.report();
    assert_eq!(
        stats(&report, zone).samples,
        1,
        "a Zone on the Transfer Queue must be measured"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}

pub fn profiler_statistics_are_consistent(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let profiler = context
        .device
        .create_profiler(ProfilerDecl::new().window(8).zones(2))
        .expect("the Gpu writes timestamps");
    let small = profiler.zone("small");
    let large = profiler.zone("large");
    for _ in 0..3 {
        context.run(|command_buffer| {
            {
                let _scope = command_buffer.profile(&profiler, small);
                command_buffer
                    .copy_buffer_to_buffer(src, dst, &[region()])
                    .expect("the copy records");
            }
            {
                let _scope = command_buffer.profile(&profiler, large);
                for _ in 0..4 {
                    command_buffer
                        .barrier(&[Barrier::buffer(
                            BufferSlice::whole(dst, SIZE as u32),
                            BufferAccess::TransferWrite,
                            BufferAccess::TransferWrite,
                        )])
                        .expect("each large copy waits for the previous write");
                    command_buffer
                        .copy_buffer_to_buffer(src, dst, &[region()])
                        .expect("the copy records");
                }
            }
        });
    }
    let report = profiler.report();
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
    context.pump();
}

pub fn profiler_decl_panics(_context: &Ctx<'_>) {
    expect_panic("a window of zero Samples", "at least one Sample", || {
        let _ = ProfilerDecl::new().window(0);
    });
    expect_panic("a recording of zero Zones", "at least one Zone", || {
        let _ = ProfilerDecl::new().zones(0);
    });
    expect_panic("zero sessions", "at least one session", || {
        let _ = ProfilerDecl::new().sessions(0);
    });
}

pub fn profiler_label_marks_without_a_profiler(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.run(|command_buffer| {
        let _label = command_buffer.label("copy");
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("the copy records");
    });
    assert_eq!(
        context.read_bytes(dst),
        source,
        "a Label must not change the work the recording runs"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
    context.pump();
}
