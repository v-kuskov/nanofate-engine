// SPDX-License-Identifier: GPL-3.0-or-later

use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{BackendError, BufferCopy, BufferDecl, BufferHandle};

use crate::context::Ctx;

const BUFFER_SIZE: u32 = 256;

pub fn frame_rotates_many_frames(context: &Ctx<'_>) {
    for round in 0..8 {
        let buffer = context
            .device
            .create_buffer(BufferDecl::device(BUFFER_SIZE).storage())
            .expect("a Gpu Buffer is created");
        let frame = context
            .device
            .frame()
            .expect("frame must keep opening Frames as they rotate");
        context.device.destroy_buffer(buffer);
        frame
            .submit(&[])
            .expect("a Frame that recorded nothing still submits and marks itself");
        assert_handle_invalid(
            context,
            buffer,
            &format!("Frame {round} must drain the Buffer destroyed during it"),
        );
    }
}

pub fn frame_submit_waits_for_points(context: &Ctx<'_>) {
    const SIZE: u32 = 64;
    const FILL: u8 = 0x5a;
    let source = context.upload(&[FILL; SIZE as usize]);
    let destination = context.download(SIZE as usize);
    let (sync, point) = context.sync_point();
    let copy = point.bump();
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    command_buffer
        .copy_buffer_to_buffer(source, destination, &[BufferCopy::whole(u64::from(SIZE))])
        .expect("the copy records");
    command_buffer
        .submit(&[], &[copy])
        .expect("the copy submits and signals its point");
    context
        .device
        .frame()
        .expect("a Frame opens")
        .submit(&[copy])
        .expect("a Frame submits after the point it waits on");
    // A Frame marks its own Sync, and opening a Frame waits for the mark of the Device Frame it
    // reuses. Two more Frames rotate the first one back in, so the copy has finished.
    context.pump();
    context.pump();
    assert_eq!(
        context.read_bytes(destination),
        vec![FILL; SIZE as usize],
        "a Frame must mark itself only once the Gpu reached the point it waits on, so the copy that signals that point finishes before the border that follows the mark"
    );
    context.device.destroy_sync(sync);
}

pub fn frame_end_invalidates_destroyed_handles(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(BUFFER_SIZE).storage())
        .expect("a Gpu Buffer is created");
    context.device.destroy_buffer(buffer);
    assert_eq!(
        context
            .device
            .buffer_size(buffer)
            .expect("destroy_buffer only queues the Buffer for Deferred Destruction"),
        BUFFER_SIZE,
        "a destroyed Buffer must stay live until the Frame border, so its size is still reported"
    );
    context.pump();
    assert_handle_invalid(
        context,
        buffer,
        "the Frame border must free the Buffer destroyed before it",
    );
}

pub fn frame_second_frame_panics(context: &Ctx<'_>) {
    let frame = context
        .device
        .frame()
        .expect("frame must open a Frame while no other Frame is open");
    let second = catch_unwind(AssertUnwindSafe(|| context.device.frame().map(|_| ())));
    let panicked = second.is_err();
    frame.end();
    assert!(
        panicked,
        "opening a second Frame while one is open must panic, because Frames do not nest"
    );
}

fn assert_handle_invalid(context: &Ctx<'_>, buffer: BufferHandle, contract: &str) {
    let size = context.device.buffer_size(buffer);
    assert!(
        matches!(&size, Err(BackendError::InvalidBufferHandle(handle)) if *handle == buffer),
        "{contract}, so buffer_size must report InvalidBufferHandle, got {size:?}"
    );
}
