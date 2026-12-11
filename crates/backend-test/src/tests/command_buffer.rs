// SPDX-License-Identifier: GPL-3.0-or-later

use backend::{
    BackendError, BufferCopy, BufferDecl, BufferSlice, ComputeShader, Descriptor, PipelineStage,
    Queue,
};

use crate::{
    context::Ctx,
    shaders::{self, Stage},
};

const SIZE: usize = 64 * 1024;
const PREVIOUS: u8 = 0xab;

pub fn command_buffer_queue_roles(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run_on(Queue::Transfer, |command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("copy_buffer_to_buffer records the copy");
    });
    assert_eq!(
        context.read_bytes(dst),
        source,
        "a copy recorded on the Transfer Queue must run on the Gpu"
    );

    let code = shaders::compile(
        shaders::compute::SINGLE_INVOCATION,
        Stage::Compute,
        "command_buffer_queue_roles",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let target = context
        .device
        .create_buffer(BufferDecl::shared(8).storage().transfer_src())
        .expect("the storage Buffer is created");
    context.write_bytes(target, &[PREVIOUS; 8]);
    context.run_on(Queue::Compute, |command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[Descriptor::StorageBuffer(BufferSlice::whole(target, 8))],
            )
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches.dispatch([1, 1, 1]);
    });
    let written = context.read_bytes(target);
    assert_eq!(
        u32::from_ne_bytes(written[..4].try_into().expect("four bytes")),
        1,
        "a Dispatch recorded on the Compute Queue must run on the Gpu"
    );

    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run_on(Queue::Main, |command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("copy_buffer_to_buffer records the copy");
    });
    assert_eq!(
        context.read_bytes(dst),
        source,
        "a copy recorded on the Main Queue must run on the Gpu"
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn command_buffer_submit_signals_points(context: &Ctx<'_>) {
    let (first_sync, first) = context.sync_point();
    let (second_sync, second) = context.sync_point();
    let first = first.bump().bump();
    let second = second.bump();
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let submission = command_buffer
        .submit(&[], &[first, second])
        .expect("a Submission that signals two Syncs submits");
    assert_eq!(
        submission.points()[0].value(),
        2,
        "the points a Submission hands back carry the values it signalled"
    );
    for point in submission.points() {
        context
            .device
            .wait_sync(*point)
            .expect("wait_sync must return once the Gpu reaches a point the Submission signalled");
    }
    for point in submission.points() {
        assert!(
            context
                .device
                .is_reached(*point)
                .expect("a live Sync reports whether its points are reached"),
            "a point must be reached once wait_sync returned for it"
        );
    }
    assert!(
        !context
            .device
            .is_reached(first.bump())
            .expect("a live Sync reports whether its points are reached"),
        "a Submission must signal the value it was given and no later one"
    );
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let empty = command_buffer
        .submit(&[], &[])
        .expect("a Submission that signals no Sync submits");
    assert!(
        empty.points().is_empty(),
        "a Submission that signals no Sync must hand back no point"
    );
    context.device.destroy_sync(first_sync);
    context.device.destroy_sync(second_sync);
}

pub fn command_buffer_drop_abandons_work(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    {
        let command_buffer = context
            .device
            .command_buffer()
            .expect("a Command Buffer opens on the Main Queue");
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("copy_buffer_to_buffer records the copy");
    }
    context.pump();
    assert_eq!(
        context.read_bytes(dst),
        vec![PREVIOUS; SIZE],
        "dropping a Command Buffer without submitting it must abandon the recording, so nothing it recorded runs"
    );
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(src, dst, &[region()])
            .expect("copy_buffer_to_buffer records the copy");
    });
    assert_eq!(
        context.read_bytes(dst),
        source,
        "a submitted recording must run the copy it recorded, so the destination is untouched only while the recording is abandoned"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn command_buffer_submit_invalid_sync_errors(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    let point = first.bump();
    context.device.destroy_sync(sync);
    context.pump();
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let waited = command_buffer.submit(&[point], &[]);
    assert!(
        matches!(&waited, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "submit must report InvalidSyncHandle when a wait point names a freed Sync, got {waited:?}"
    );
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens on the Main Queue");
    let signalled = command_buffer.submit(&[], &[point]);
    assert!(
        matches!(&signalled, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "submit must report InvalidSyncHandle when a signal point names a freed Sync, got {signalled:?}"
    );
}

pub fn command_buffer_cross_queue_ordering(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let shared = context
        .device
        .create_buffer(
            BufferDecl::download(SIZE as u32)
                .transfer_dst()
                .transfer_src(),
        )
        .expect("a Host Buffer the Transfer Queue writes and the Main Queue reads is created");
    let dst = context.download(SIZE);
    context.write_bytes(shared, &[PREVIOUS; SIZE]);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    let (transfer_sync, first) = context.sync_point();
    let transferred = first.bump().at(PipelineStage::Transfer);
    let command_buffer = context
        .device
        .command_buffer_on(Queue::Transfer)
        .expect("a Command Buffer opens on the Transfer Queue");
    command_buffer
        .copy_buffer_to_buffer(src, shared, &[region()])
        .expect("the Transfer Queue records the copy into the shared Buffer");
    let submission = command_buffer
        .submit(&[], &[transferred])
        .expect("the Transfer Queue Submission submits");
    assert_eq!(
        submission.points()[0].value(),
        1,
        "the Transfer Queue Submission hands back the value it signalled"
    );
    let (main_sync, first) = context.sync_point();
    let finished = first.bump();
    let command_buffer = context
        .device
        .command_buffer_on(Queue::Main)
        .expect("a Command Buffer opens on the Main Queue");
    command_buffer
        .copy_buffer_to_buffer(shared, dst, &[region()])
        .expect("the Main Queue records the copy out of the shared Buffer");
    let submission = command_buffer
        .submit(&[transferred], &[finished])
        .expect("the Main Queue Submission waits on the Transfer point and submits");
    assert_eq!(
        submission.points()[0].value(),
        1,
        "the Main Queue Submission hands back the value it signalled"
    );
    context
        .device
        .wait_sync(finished)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert_eq!(
        context.read_bytes(shared),
        source,
        "the Transfer Queue copy must write the shared Buffer before the Main Queue reads it"
    );
    assert_eq!(
        context.read_bytes(dst),
        source,
        "a Main Queue Submission waiting on a Transfer Queue point must read what that Transfer Queue Submission wrote"
    );
    context.device.destroy_sync(transfer_sync);
    context.device.destroy_sync(main_sync);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(shared);
    context.device.destroy_buffer(dst);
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
