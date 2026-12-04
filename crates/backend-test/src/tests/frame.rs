use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{
    BackendError,
    vulkan::{BufferDecl, BufferHandle},
};

use crate::context::Ctx;

const BUFFER_SIZE: u32 = 256;

pub fn frame_opens_and_ends(context: &Ctx<'_>) {
    let frame = context
        .device
        .frame()
        .expect("frame must open a Frame while no other Frame is open");
    frame.end();
    let frame = context
        .device
        .frame()
        .expect("frame must open a Frame once the previous one ended");
    frame.end();
}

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
        frame.end();
        assert_handle_invalid(
            context,
            buffer,
            &format!("Frame {round} must drain the Buffer destroyed during it"),
        );
    }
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
