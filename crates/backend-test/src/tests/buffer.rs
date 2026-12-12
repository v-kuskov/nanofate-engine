// SPDX-License-Identifier: GPL-3.0-or-later

use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{BackendError, BufferCopy, BufferDecl};

use crate::context::Ctx;

type Placement = fn(u32) -> BufferDecl<'static>;
type Usage = fn(BufferDecl<'static>) -> BufferDecl<'static>;

pub fn buffer_placements_accept_usage_matrix(context: &Ctx<'_>) {
    const SIZE: u32 = 256;
    let placements: [(&str, Placement); 4] = [
        ("device", BufferDecl::device),
        ("upload", BufferDecl::upload),
        ("download", BufferDecl::download),
        ("shared", BufferDecl::shared),
    ];
    let usages: [(&str, Usage); 5] = [
        ("storage", BufferDecl::storage),
        ("uniform", BufferDecl::uniform),
        ("indirect", BufferDecl::indirect),
        ("address", BufferDecl::address),
        (
            "acceleration structure input",
            BufferDecl::acceleration_structure_input,
        ),
    ];
    for (placement, place) in placements {
        for (usage, use_it) in usages {
            let decl = use_it(place(SIZE));
            let buffer = context.device.create_buffer(decl).unwrap_or_else(|error| {
                panic!("a {placement} Buffer with {usage} usage must be creatable, not {error:?}")
            });
            assert_eq!(
                context
                    .device
                    .buffer_size(buffer)
                    .expect("the Buffer is live"),
                SIZE,
                "a {placement} Buffer with {usage} usage must report the size it was declared with"
            );
            context.device.destroy_buffer(buffer);
        }
    }
    context.pump();
}

pub fn buffer_size_reports_declared_size(context: &Ctx<'_>) {
    for size in [1, 4, 64, 4096] {
        let buffer = context
            .device
            .create_buffer(BufferDecl::device(size).storage())
            .expect("a device Buffer is created");
        assert_eq!(
            context
                .device
                .buffer_size(buffer)
                .expect("the Buffer is live"),
            size,
            "buffer_size must report the size the BufferDecl declared"
        );
        context.device.destroy_buffer(buffer);
    }
    context.pump();
}

pub fn buffer_device_address_arithmetic(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(1024).storage().address())
        .expect("a device Buffer with address usage is created");
    let address = context
        .device
        .buffer_address(buffer)
        .expect("a Buffer declared with BufferDecl::address has a Device Address");
    assert_eq!(
        (address + 16) - address,
        16,
        "subtracting the base Device Address from an offset one must give the offset"
    );
    assert_eq!(
        (address - 8) + 8,
        address,
        "adding back an offset a Device Address was moved down by must return it"
    );
    let mut moved = address;
    moved += 32;
    assert_eq!(
        moved - address,
        32,
        "AddAssign must move a Device Address by the offset"
    );
    moved -= 32;
    assert_eq!(
        moved, address,
        "SubAssign must move a Device Address back by the offset"
    );
    let other = context
        .device
        .create_buffer(BufferDecl::device(1024).storage().address())
        .expect("a second device Buffer with address usage is created");
    let other_address = context
        .device
        .buffer_address(other)
        .expect("the second Buffer has a Device Address");
    assert_ne!(
        address, other_address,
        "two live Buffers must not share a Device Address, their memory must not alias"
    );
    context.device.destroy_buffer(buffer);
    context.device.destroy_buffer(other);
    context.pump();
}

pub fn buffer_address_without_usage_panics(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(64).storage())
        .expect("a device Buffer is created");
    let address = catch_unwind(AssertUnwindSafe(|| context.device.buffer_address(buffer)));
    assert!(
        address.is_err(),
        "buffer_address must panic when the Buffer was created without BufferDecl::address"
    );
    context.device.destroy_buffer(buffer);
    context.pump();
}

pub fn buffer_map_type_size_mismatch(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::upload(4).storage())
        .expect("an upload Buffer is created");
    let error = context
        .device
        .map_buffer::<u64>(buffer)
        .expect_err("mapping a 4-byte Buffer as a u64 must fail");
    assert!(
        matches!(
            error,
            BackendError::MapTypeSizeMismatch {
                buffer_size: 4,
                type_size: 8
            }
        ),
        "map_buffer must report MapTypeSizeMismatch with both sizes, not {error:?}"
    );
    context
        .device
        .map_buffer::<u32>(buffer)
        .expect("a u32 fits in a 4-byte Buffer");
    context
        .device
        .unmap_buffer(buffer)
        .expect("the mapping ends");
    context.device.destroy_buffer(buffer);
    context.pump();
}

#[allow(
    unsafe_code,
    reason = "the test writes a pattern through the mapping that the Gpu reads"
)]
pub fn buffer_map_roundtrip(context: &Ctx<'_>) {
    let pattern = (0..=255u8).collect::<Vec<u8>>();
    let size = pattern.len() as u32;
    let upload = context
        .device
        .create_buffer(BufferDecl::upload(size))
        .expect("an upload Buffer is created");
    let pointer = context
        .device
        .map_buffer::<u8>(upload)
        .expect("an upload Buffer maps");
    // SAFETY: the Buffer was created with `size`, which is `pattern.len()`, and `map_buffer`
    // maps the whole Buffer until `unmap_buffer`, so `pointer` is valid for `pattern.len()`
    // bytes.
    unsafe { std::slice::from_raw_parts_mut(pointer.as_ptr(), pattern.len()) }
        .copy_from_slice(&pattern);
    context
        .device
        .unmap_buffer(upload)
        .expect("the mapping ends");
    let pointer = context
        .device
        .map_buffer::<u8>(upload)
        .expect("the upload Buffer maps a second time");
    // SAFETY: this is a second mapping of the same Buffer, which still holds `pattern.len()`
    // bytes, and `map_buffer` keeps the whole Buffer mapped until `unmap_buffer`.
    let read = unsafe { std::slice::from_raw_parts(pointer.as_ptr(), pattern.len()) };
    assert_eq!(
        read, pattern,
        "a second mapping must read back what the first one wrote"
    );
    context
        .device
        .unmap_buffer(upload)
        .expect("the mapping ends");
    let download = context
        .device
        .create_buffer(BufferDecl::download(size))
        .expect("a download Buffer is created");
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(
                upload,
                download,
                &[BufferCopy {
                    src_offset: 0,
                    dst_offset: 0,
                    size: u64::from(size),
                }],
            )
            .expect("the Buffers copy");
    });
    assert_eq!(
        context.read_bytes(download),
        pattern,
        "a Gpu copy must carry every byte the host wrote into the download Buffer"
    );
    context.device.destroy_buffer(upload);
    context.device.destroy_buffer(download);
    context.pump();
}

pub fn buffer_zero_size_panics(context: &Ctx<'_>) {
    let placements: [(&str, Placement); 4] = [
        ("device", BufferDecl::device),
        ("upload", BufferDecl::upload),
        ("download", BufferDecl::download),
        ("shared", BufferDecl::shared),
    ];
    for (placement, place) in placements {
        let created = catch_unwind(AssertUnwindSafe(|| {
            context.device.create_buffer(place(0).storage())
        }));
        assert!(
            created.is_err(),
            "create_buffer must panic on a zero-size {placement} BufferDecl"
        );
    }
}

pub fn buffer_without_usage_panics(context: &Ctx<'_>) {
    let created = catch_unwind(AssertUnwindSafe(|| {
        context.device.create_buffer(BufferDecl::device(64))
    }));
    assert!(
        created.is_err(),
        "create_buffer must panic on a Gpu Buffer declared without a usage"
    );
    let placements: [(&str, Placement); 3] = [
        ("upload", BufferDecl::upload),
        ("download", BufferDecl::download),
        ("shared", BufferDecl::shared),
    ];
    for (placement, place) in placements {
        let buffer = context
            .device
            .create_buffer(place(64))
            .unwrap_or_else(|error| {
                panic!("a {placement} Buffer declares its own usage, not {error:?}")
            });
        context.device.destroy_buffer(buffer);
    }
}

pub fn buffer_destroy_invalidates_handle(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(128).storage())
        .expect("a device Buffer is created");
    context.device.destroy_buffer(buffer);
    assert_eq!(
        context
            .device
            .buffer_size(buffer)
            .expect("destruction is deferred to the Frame border"),
        128,
        "a destroyed Buffer must still report its size until the Frame border"
    );
    context.pump();
    let error = context
        .device
        .buffer_size(buffer)
        .expect_err("a Buffer destroyed before the Frame border is invalid after it");
    assert!(
        matches!(error, BackendError::InvalidBufferHandle(handle) if handle == buffer),
        "buffer_size must report InvalidBufferHandle for the destroyed Buffer, not {error:?}"
    );
}

pub fn buffer_invalid_handle_errors(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::upload(64).storage().address())
        .expect("an upload Buffer is created");
    context.device.destroy_buffer(buffer);
    context.pump();
    let error = context
        .device
        .buffer_size(buffer)
        .expect_err("a destroyed Buffer is invalid");
    assert!(
        matches!(error, BackendError::InvalidBufferHandle(handle) if handle == buffer),
        "buffer_size must report InvalidBufferHandle, not {error:?}"
    );
    let error = context
        .device
        .map_buffer::<u8>(buffer)
        .expect_err("a destroyed Buffer cannot be mapped");
    assert!(
        matches!(error, BackendError::InvalidBufferHandle(handle) if handle == buffer),
        "map_buffer must report InvalidBufferHandle, not {error:?}"
    );
    let error = context
        .device
        .unmap_buffer(buffer)
        .expect_err("a destroyed Buffer cannot be unmapped");
    assert!(
        matches!(error, BackendError::InvalidBufferHandle(handle) if handle == buffer),
        "unmap_buffer must report InvalidBufferHandle, not {error:?}"
    );
    let error = context
        .device
        .buffer_address(buffer)
        .expect_err("a destroyed Buffer has no Device Address");
    assert!(
        matches!(error, BackendError::InvalidBufferHandle(handle) if handle == buffer),
        "buffer_address must report InvalidBufferHandle, not {error:?}"
    );
    context.device.destroy_buffer(buffer);
}
