use backend::{
    BackendError,
    vulkan::{BufferCopy, PipelineStage},
};

use crate::context::Ctx;

const SIZE: usize = 256;
const PREVIOUS: u8 = 0xab;

pub fn sync_point_starts_unreached(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    assert_eq!(
        first.handle(),
        sync,
        "SyncHandle::point must name the Sync it is a point of"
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
        signalled.handle(),
        sync,
        "SubmitHandle::bump must keep the Sync the point belongs to"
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
        submission.points().len(),
        1,
        "a Submission must hand back one point per Sync it signals"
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
    assert_eq!(
        second.handle(),
        sync,
        "SubmitHandle::bump must keep the Sync the point belongs to"
    );
    assert_eq!(
        third.handle(),
        sync,
        "SubmitHandle::bump must keep the Sync the point belongs to"
    );
    let staged = second.at(PipelineStage::Transfer);
    assert_eq!(
        staged.handle(),
        sync,
        "SubmitHandle::at must keep the Sync the point belongs to"
    );
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let submission = command_buffer
        .submit(&[], &[staged])
        .expect("a Submission that signals one Sync submits");
    assert_eq!(
        submission.points().len(),
        1,
        "a Submission must hand back one point per Sync it signals"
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
    assert!(
        !context
            .device
            .is_reached(third)
            .expect("a live Sync reports whether its points are reached"),
        "SubmitHandle::bump must advance the value, so a point no Submission signalled stays unreached"
    );
    assert!(
        !context
            .device
            .is_reached(staged.bump())
            .expect("a live Sync reports whether its points are reached"),
        "SubmitHandle::bump must advance the value and keep the Pipeline Stage, so the point after a staged point stays unreached"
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
