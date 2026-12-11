// SPDX-License-Identifier: GPL-3.0-or-later

use backend::{BackendError, BufferCopy, PipelineStage};

use crate::context::Ctx;

const SIZE: usize = 256;
const PREVIOUS: u8 = 0xab;

pub fn sync_first_point_is_reached(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    assert_eq!(
        first.value(),
        0,
        "SyncHandle::point must name the first value of the Sync it is a point of"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a Sync starts at the value of its first point, so that point is reached before any Submission signals it"
    );
    let signalled = first.bump();
    assert_eq!(
        signalled.value(),
        1,
        "SubmitHandle::bump must advance the value of the point it is a bump of"
    );
    assert!(
        !context
            .device
            .is_reached(signalled)
            .expect("a live Sync reports whether its points are reached"),
        "the first point a Submission can signal must stay unreached until a Submission signals it"
    );
    context.device.destroy_sync(sync);
}

pub fn sync_signal_and_wait(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    let (sync, first) = context.sync_point();
    let signalled = first.bump();
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    command_buffer
        .copy_buffer_to_buffer(src, dst, &[region()])
        .expect("copy_buffer_to_buffer records the copy");
    let submission = command_buffer
        .submit(&[], &[signalled])
        .expect("a Submission that signals one Sync submits");
    assert_eq!(
        submission.points()[0].value(),
        1,
        "the point a Submission hands back carries the value it signalled"
    );
    context
        .device
        .wait_sync(signalled)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert!(
        context
            .device
            .is_reached(signalled)
            .expect("a live Sync reports whether its points are reached"),
        "a point must be reached once wait_sync returned for it"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a point is reached once a Submission signals its Sync at that value or higher"
    );
    assert_eq!(
        context.read_bytes(dst),
        source,
        "the work a Submission waits for must have run once wait_sync returned for the point it signalled"
    );
    context.device.destroy_sync(sync);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn sync_point_values_advance(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    let second = first.bump();
    let third = second.bump();
    let staged = second.at(PipelineStage::Transfer);
    assert_eq!(
        second.value(),
        1,
        "SubmitHandle::bump must advance the value of the point it is a bump of"
    );
    assert_eq!(
        third.value(),
        2,
        "a second SubmitHandle::bump must advance the value again"
    );
    assert_eq!(
        staged.value(),
        1,
        "SubmitHandle::at must change only the Pipeline Stage a wait holds back, not the value"
    );
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let submission = command_buffer
        .submit(&[], &[staged])
        .expect("a Submission that signals one Sync submits");
    assert_eq!(
        submission.points()[0].value(),
        1,
        "the point a Submission hands back carries the value it signalled, not the Pipeline Stage a wait uses"
    );
    context
        .device
        .wait_sync(staged)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "the first point is reached once a Submission signals a later point of the same Sync"
    );
    assert!(
        context
            .device
            .is_reached(second)
            .expect("a live Sync reports whether its points are reached"),
        "the point a Submission signalled must be reached once wait_sync returned for it"
    );
    assert_eq!(
        staged.bump().value(),
        2,
        "SubmitHandle::bump must advance the value of a staged point"
    );
    assert!(
        !context
            .device
            .is_reached(third)
            .expect("a live Sync reports whether its points are reached"),
        "SubmitHandle::bump must advance the value, so a point no Submission signalled stays unreached"
    );
    context.device.destroy_sync(sync);
}

pub fn sync_wait_on_destroyed_sync_errors(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    let signalled = first.bump();
    context.device.destroy_sync(sync);
    assert!(
        !context
            .device
            .is_reached(signalled)
            .expect("destroy_sync only queues the Sync for Deferred Destruction"),
        "a Sync destroyed before the Frame border must stay live until it"
    );
    context.pump();
    let waited = context.device.wait_sync(signalled);
    assert!(
        matches!(&waited, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "wait_sync must report InvalidSyncHandle once the Sync is freed, got {waited:?}"
    );
    let reached = context.device.is_reached(signalled);
    assert!(
        matches!(&reached, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "is_reached must report InvalidSyncHandle once the Sync is freed, got {reached:?}"
    );
}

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
