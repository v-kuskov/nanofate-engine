use std::sync::Arc;

use ::backend::vulkan::{Buffer, BufferDecl, Device, DeviceAddress};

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

type KindDeclFn = fn(usize) -> BufferDecl<'static>;

const GPU_CASE: (&str, KindDeclFn) = ("gpu", BufferDecl::gpu);
const UPLOAD_CASE: (&str, KindDeclFn) = ("upload", BufferDecl::upload);
const DOWNLOAD_CASE: (&str, KindDeclFn) = ("download", BufferDecl::download);
const SHARED_CASE: (&str, KindDeclFn) = ("shared", BufferDecl::shared);

const MEMORY_CASES: [(&str, KindDeclFn); 4] = [GPU_CASE, UPLOAD_CASE, DOWNLOAD_CASE, SHARED_CASE];
const HOST_CASES: [(&str, KindDeclFn); 3] = [UPLOAD_CASE, DOWNLOAD_CASE, SHARED_CASE];

fn create_buffer(context: &str, device: &Arc<Device>, decl: BufferDecl<'static>) -> Buffer {
    device
        .create_buffer(decl)
        .unwrap_or_else(|error| panic!("{context}: {error}"))
}

fn create_drop(context: &str, device: &Arc<Device>, decl: BufferDecl<'static>) {
    drop(create_buffer(context, device, decl));
}

fn device_address_of(
    context: &str,
    device: &Arc<Device>,
    decl: BufferDecl<'static>,
) -> DeviceAddress {
    let buffer = create_buffer(context, device, decl);
    buffer
        .device_address()
        .unwrap_or_else(|| panic!("{context}: no device address"))
}

fn map_roundtrip(context: &str, device: &Arc<Device>, decl: BufferDecl<'static>) {
    let mut buffer = create_buffer(context, device, decl);
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    unsafe {
        *mapped.as_ptr() = 0x5A;
        assert_eq!(*mapped.as_ptr(), 0x5A, "{context}: read back");
    }
    buffer.unmap();
    let remapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map again: {error}"));
    assert_eq!(
        unsafe { *remapped.as_ptr() },
        0x5A,
        "{context}: read after remap"
    );
    buffer.unmap();
}

pub fn buffer_create_memory_usage_matrix(device: &Arc<Device>) {
    for (case_name, case_decl) in MEMORY_CASES {
        for (usage_name, usage) in USAGES {
            let decl = usage(case_decl(SIZE));
            let context = format!("{case_name}/{usage_name}");
            create_drop(&context, device, decl);
        }
    }
}

pub fn buffer_map_unmap_host_memory(device: &Arc<Device>) {
    for (case_name, case_decl) in HOST_CASES {
        for (address_name, with_address) in [("no_address", false), ("address", true)] {
            let mut decl = case_decl(SIZE).vertex();
            if with_address {
                decl = decl.address();
            }
            let context = format!("{case_name}/{address_name}");
            map_roundtrip(&context, device, decl);
        }
    }
}

pub fn buffer_device_address(device: &Arc<Device>) {
    for (case_name, case_decl) in MEMORY_CASES {
        for (usage_name, usage) in USAGES {
            let decl = usage(case_decl(SIZE)).address();
            let context = format!("{case_name}/{usage_name}");
            let address = device_address_of(&context, device, decl);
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
