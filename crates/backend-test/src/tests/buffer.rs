// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of Buffer creation, host access, and the Device Address a Buffer reports.

use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{BackendError, BufferDecl, BufferHandle, vk};

use crate::context::Ctx;

type Placement = fn(u32) -> BufferDecl<'static>;
type Usage = fn(BufferDecl<'static>) -> BufferDecl<'static>;

/// Every placement a Buffer can be created in.
fn placements() -> [(&'static str, Placement); 4] {
    [
        ("device", BufferDecl::device),
        ("upload", BufferDecl::upload),
        ("download", BufferDecl::download),
        ("shared", BufferDecl::shared),
    ]
}

/// Every usage a caller can chain onto a placement.
fn usages() -> [(&'static str, Usage); 5] {
    [
        ("storage", BufferDecl::storage),
        ("uniform", BufferDecl::uniform),
        ("indirect", BufferDecl::indirect),
        ("address", BufferDecl::address),
        (
            "acceleration structure input",
            BufferDecl::acceleration_structure_input,
        ),
    ]
}

pub fn buffer_placements_accept_usage_matrix(context: &Ctx<'_>) {
    const SIZE: u32 = 256;
    let mut created: Vec<(String, BufferHandle)> = Vec::new();
    for (placement, place) in placements() {
        for (usage, use_it) in usages() {
            let buffer = context
                .device
                .create_buffer(use_it(place(SIZE)))
                .unwrap_or_else(|error| {
                    panic!(
                        "a {placement} Buffer with {usage} usage must be creatable, not {error:?}"
                    )
                });
            created.push((format!("a {placement} Buffer with {usage} usage"), buffer));
        }
    }
    let inspected = created.clone();
    context.resolve(move |resolver| {
        for (what, buffer) in inspected {
            assert_eq!(
                resolver.buffer_size(buffer).expect("the Buffer is live"),
                SIZE,
                "{what} must report the size it was declared with"
            );
        }
    });
    for (_, buffer) in created {
        context.device.destroy_buffer(buffer);
    }
}

pub fn buffer_size_reports_declared_size(context: &Ctx<'_>) {
    let sizes = [1u32, 4, 64, 4096];
    let buffers = sizes
        .iter()
        .map(|size| {
            context
                .device
                .create_buffer(BufferDecl::device(*size).storage())
                .expect("a Gpu Buffer is created")
        })
        .collect::<Vec<_>>();
    let live = buffers.clone();
    context.resolve(move |resolver| {
        for (size, buffer) in sizes.iter().zip(&live) {
            assert_eq!(
                resolver.buffer_size(*buffer).expect("the Buffer is live"),
                *size,
                "buffer_size must report the size the BufferDecl declared"
            );
        }
    });
    for buffer in buffers {
        context.device.destroy_buffer(buffer);
    }
}

pub fn buffer_device_address_matches_resolver(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(1024).storage().address())
        .expect("a Gpu Buffer with address usage is created");
    let other = context
        .device
        .create_buffer(BufferDecl::device(1024).storage().address())
        .expect("a second Gpu Buffer with address usage is created");
    let address = context
        .device
        .buffer_address(buffer)
        .expect("a Buffer declared with BufferDecl::address has a Device Address");
    assert_ne!(
        address, 0,
        "a Buffer declared with BufferDecl::address must report a Device Address"
    );
    assert_ne!(
        address,
        context
            .device
            .buffer_address(other)
            .expect("the second Buffer has a Device Address"),
        "two live Buffers must not share a Device Address, their memory must not alias"
    );
    context.resolve(move |resolver| {
        assert_eq!(
            resolver.buffer_address(buffer).expect("the Buffer is live"),
            Some(address),
            "the Resolver must report the Device Address the Gpu gave the Buffer"
        );
    });
    context.device.destroy_buffer(buffer);
    context.device.destroy_buffer(other);
}

pub fn buffer_address_without_usage_panics(context: &Ctx<'_>) {
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(64).storage())
        .expect("a Gpu Buffer is created");
    context.resolve(move |resolver| {
        assert_eq!(
            resolver.buffer_address(buffer).expect("the Buffer is live"),
            None,
            "a Buffer declared without BufferDecl::address has no Device Address, so no shader \
             reaches it"
        );
    });
    let address = catch_unwind(AssertUnwindSafe(|| context.device.buffer_address(buffer)));
    assert!(
        address.is_err(),
        "buffer_address must panic when the Buffer was created without BufferDecl::address"
    );
    context.device.destroy_buffer(buffer);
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
}

pub fn buffer_map_roundtrip(context: &Ctx<'_>) {
    let pattern = (0..=255u8).collect::<Vec<u8>>();
    let size = u32::try_from(pattern.len()).expect("the pattern fits a Buffer");
    let upload = context
        .device
        .create_buffer(BufferDecl::upload(size))
        .expect("an upload Buffer is created");
    context.write_bytes(upload, &pattern);
    assert_eq!(
        context.read_bytes(upload, pattern.len()),
        pattern,
        "a second mapping must read back what the first one wrote"
    );
    let download = context
        .device
        .create_buffer(BufferDecl::download(size))
        .expect("a download Buffer is created");
    context.run(move |command_buffer, resolver| {
        let copy = vk::BufferCopy::default().size(u64::from(size));
        let source = resolver.buffer(upload).expect("the upload Buffer is live");
        let target = resolver
            .buffer(download)
            .expect("the download Buffer is live");
        // SAFETY: `command_buffer` is recording on the device that owns both Buffers, and `copy`
        // outlives the call.
        unsafe {
            resolver.device().cmd_copy_buffer(
                command_buffer,
                source,
                target,
                std::slice::from_ref(&copy),
            );
        }
    });
    assert_eq!(
        context.read_bytes(download, pattern.len()),
        pattern,
        "a Gpu copy must carry every byte the host wrote into the download Buffer"
    );
    context.device.destroy_buffer(upload);
    context.device.destroy_buffer(download);
}

pub fn buffer_zero_size_panics(context: &Ctx<'_>) {
    for (placement, place) in placements() {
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
    let places = [
        ("upload", BufferDecl::upload(64)),
        ("download", BufferDecl::download(64)),
        ("shared", BufferDecl::shared(64)),
    ];
    for (placement, decl) in places {
        let buffer = context.device.create_buffer(decl).unwrap_or_else(|error| {
            panic!("a {placement} Buffer declares its own usage, not {error:?}")
        });
        context.device.destroy_buffer(buffer);
    }
}
