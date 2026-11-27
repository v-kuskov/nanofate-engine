use std::sync::Arc;

use ::backend::vulkan::{Buffer, BufferDecl, Device};

type MemoryFn = fn(usize) -> BufferDecl<'static>;
type UsageFn = fn(BufferDecl<'static>) -> BufferDecl<'static>;

const SIZE: usize = 256;

const MEMORY_KINDS: [(&str, MemoryFn); 4] = [
    ("gpu", BufferDecl::gpu),
    ("upload", BufferDecl::upload),
    ("download", BufferDecl::download),
    ("shared", BufferDecl::shared),
];

const HOST_MEMORY_KINDS: [(&str, MemoryFn); 3] = [
    ("upload", BufferDecl::upload),
    ("download", BufferDecl::download),
    ("shared", BufferDecl::shared),
];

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

pub fn buffer_create_memory_usage_matrix(device: &Arc<Device>) {
    for &(memory_name, memory) in &MEMORY_KINDS {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(memory(SIZE));
            device
                .clone()
                .create_buffer(decl)
                .unwrap_or_else(|error| panic!("{memory_name}/{usage_name}: {error}"));
        }
    }
}

pub fn buffer_map_unmap_host_memory(device: &Arc<Device>) {
    for &(memory_name, memory) in &HOST_MEMORY_KINDS {
        for (address_name, with_address) in [("no_address", false), ("address", true)] {
            let decl = memory(SIZE).vertex();
            let decl = if with_address { decl.address() } else { decl };
            let mut buffer = device
                .clone()
                .create_buffer(decl)
                .unwrap_or_else(|error| panic!("{memory_name}/{address_name}: {error}"));
            map_roundtrip(memory_name, address_name, &mut buffer);
        }
    }
}

fn map_roundtrip(memory_name: &str, address_name: &str, buffer: &mut Buffer) {
    let context = format!("{memory_name}/{address_name}");
    let ptr = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    unsafe {
        ptr.as_ptr().write(0x5A);
        assert_eq!(ptr.as_ptr().read(), 0x5A, "{context}: read back");
    }
    buffer.unmap();
    let ptr = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map again: {error}"));
    unsafe {
        assert_eq!(ptr.as_ptr().read(), 0x5A, "{context}: read after remap");
    }
    buffer.unmap();
}

pub fn buffer_device_address(device: &Arc<Device>) {
    for &(memory_name, memory) in &MEMORY_KINDS {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(memory(SIZE)).address();
            let buffer = device
                .clone()
                .create_buffer(decl)
                .unwrap_or_else(|error| panic!("{memory_name}/{usage_name}: {error}"));
            let address = buffer
                .device_address()
                .unwrap_or_else(|| panic!("{memory_name}/{usage_name}: no device address"));
            let context = format!("{memory_name}/{usage_name}");
            assert_ne!(*address, 0, "{context}: zero address");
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
