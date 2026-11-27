use std::sync::Arc;

use ::backend::vulkan::{
    BufferDecl, Device, DeviceAddress, HostBuffer, HostBufferType, SharedBuffer,
};

const SIZE: usize = 256;

type UsageFn = fn(BufferDecl<'static>) -> BufferDecl<'static>;

const USAGES: [(&str, UsageFn); 6] = [
    ("storage", BufferDecl::storage),
    ("uniform", BufferDecl::uniform),
    ("vertex", BufferDecl::vertex),
    ("index", BufferDecl::index),
    ("indirect", BufferDecl::indirect),
    ("all", all_usages),
];

fn all_usages(decl: BufferDecl<'static>) -> BufferDecl<'static> {
    decl.storage().uniform().vertex().index().indirect()
}

#[derive(Clone, Copy)]
enum MemoryKind {
    Gpu,
    Upload,
    Download,
    Shared,
}

const MEMORY_KINDS: [(&str, MemoryKind); 4] = [
    ("gpu", MemoryKind::Gpu),
    ("upload", MemoryKind::Upload),
    ("download", MemoryKind::Download),
    ("shared", MemoryKind::Shared),
];

const HOST_MEMORY_KINDS: [(&str, MemoryKind); 3] = [
    ("upload", MemoryKind::Upload),
    ("download", MemoryKind::Download),
    ("shared", MemoryKind::Shared),
];

pub fn buffer_create_memory_usage_matrix(device: &Arc<Device>) {
    for &(memory_name, memory) in &MEMORY_KINDS {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(BufferDecl::new(SIZE));
            let context = format!("{memory_name}/{usage_name}");
            create_drop(device, memory, decl, &context);
        }
    }
}

fn create_drop(device: &Arc<Device>, kind: MemoryKind, decl: BufferDecl<'static>, context: &str) {
    match kind {
        MemoryKind::Gpu => {
            let _ = device
                .clone()
                .create_gpu_buffer(decl)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
        MemoryKind::Upload => {
            let _ = device
                .clone()
                .create_host_buffer(decl, HostBufferType::Upload)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
        MemoryKind::Download => {
            let _ = device
                .clone()
                .create_host_buffer(decl, HostBufferType::Download)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
        MemoryKind::Shared => {
            let _ = device
                .clone()
                .create_shared_buffer(decl)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
    }
}

pub fn buffer_map_unmap_host_memory(device: &Arc<Device>) {
    for &(memory_name, kind) in &HOST_MEMORY_KINDS {
        for (address_name, with_address) in [("no_address", false), ("address", true)] {
            let mut decl = BufferDecl::new(SIZE).vertex();
            if with_address {
                decl = decl.address();
            }
            let context = format!("{memory_name}/{address_name}");
            match kind {
                MemoryKind::Upload => map_roundtrip_host(
                    &context,
                    device
                        .clone()
                        .create_host_buffer(decl, HostBufferType::Upload)
                        .unwrap_or_else(|error| panic!("{context}: {error}")),
                ),
                MemoryKind::Download => map_roundtrip_host(
                    &context,
                    device
                        .clone()
                        .create_host_buffer(decl, HostBufferType::Download)
                        .unwrap_or_else(|error| panic!("{context}: {error}")),
                ),
                MemoryKind::Shared => map_roundtrip_shared(
                    &context,
                    device
                        .clone()
                        .create_shared_buffer(decl)
                        .unwrap_or_else(|error| panic!("{context}: {error}")),
                ),
                MemoryKind::Gpu => unreachable!("gpu buffer is not host memory"),
            }
        }
    }
}

fn map_roundtrip_host(context: &str, buffer: HostBuffer) {
    let mut mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    unsafe {
        mapped.as_mut_ptr().write(0x5A);
        assert_eq!(mapped.as_ptr().read(), 0x5A, "{context}: read back");
    }
    let buffer = mapped.unmap();
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map again: {error}"));
    unsafe {
        assert_eq!(mapped.as_ptr().read(), 0x5A, "{context}: read after remap");
    }
    let _ = mapped.unmap();
}

fn map_roundtrip_shared(context: &str, buffer: SharedBuffer) {
    let mut mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    unsafe {
        mapped.as_mut_ptr().write(0x5A);
        assert_eq!(mapped.as_ptr().read(), 0x5A, "{context}: read back");
    }
    let buffer = mapped.unmap();
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map again: {error}"));
    unsafe {
        assert_eq!(mapped.as_ptr().read(), 0x5A, "{context}: read after remap");
    }
    let _ = mapped.unmap();
}

pub fn buffer_device_address(device: &Arc<Device>) {
    for &(memory_name, memory) in &MEMORY_KINDS {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(BufferDecl::new(SIZE)).address();
            let context = format!("{memory_name}/{usage_name}");
            let address = device_address_of(device, memory, decl, &context);
            assert_ne!(address.as_u64(), 0, "{context}: zero address");
            let offset = address + 8;
            assert_eq!(offset - 8, address, "{context}: sub offset");
            assert_eq!(offset - address, 8, "{context}: distance");
            let mut cursor = address;
            cursor += 8;
            assert_eq!(cursor, offset, "{context}: add assign");
            cursor -= 8;
            assert_eq!(cursor, address, "{context}: sub assign");
        }
    }
}

fn device_address_of(
    device: &Arc<Device>,
    kind: MemoryKind,
    decl: BufferDecl<'static>,
    context: &str,
) -> DeviceAddress {
    let address = match kind {
        MemoryKind::Gpu => device
            .clone()
            .create_gpu_buffer(decl)
            .unwrap_or_else(|error| panic!("{context}: {error}"))
            .device_address(),
        MemoryKind::Upload => device
            .clone()
            .create_host_buffer(decl, HostBufferType::Upload)
            .unwrap_or_else(|error| panic!("{context}: {error}"))
            .device_address(),
        MemoryKind::Download => device
            .clone()
            .create_host_buffer(decl, HostBufferType::Download)
            .unwrap_or_else(|error| panic!("{context}: {error}"))
            .device_address(),
        MemoryKind::Shared => device
            .clone()
            .create_shared_buffer(decl)
            .unwrap_or_else(|error| panic!("{context}: {error}"))
            .device_address(),
    };
    address.unwrap_or_else(|| panic!("{context}: no device address"))
}
