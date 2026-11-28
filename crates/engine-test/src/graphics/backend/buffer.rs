use std::sync::Arc;

use ::backend::BackendError;
use ::backend::vulkan::{
    AddressableBuffer, BufferDecl, Device, DeviceAddress, GpuBuffer, HostBuffer, HostBufferType,
    MappableBuffer, SharedBuffer,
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

type CreateFn<B> = fn(&Arc<Device>, BufferDecl<'static>) -> Result<B, BackendError>;

fn create_gpu(device: &Arc<Device>, decl: BufferDecl<'static>) -> Result<GpuBuffer, BackendError> {
    device.create_gpu_buffer(decl)
}

fn create_upload(
    device: &Arc<Device>,
    decl: BufferDecl<'static>,
) -> Result<HostBuffer, BackendError> {
    device.create_host_buffer(decl, HostBufferType::Upload)
}

fn create_download(
    device: &Arc<Device>,
    decl: BufferDecl<'static>,
) -> Result<HostBuffer, BackendError> {
    device.create_host_buffer(decl, HostBufferType::Download)
}

fn create_shared(
    device: &Arc<Device>,
    decl: BufferDecl<'static>,
) -> Result<SharedBuffer, BackendError> {
    device.create_shared_buffer(decl)
}

fn create_drop<B>(
    context: &str,
    device: &Arc<Device>,
    create: CreateFn<B>,
    decl: BufferDecl<'static>,
) {
    let _ = create(device, decl).unwrap_or_else(|error| panic!("{context}: {error}"));
}

fn device_address_of<B: AddressableBuffer>(
    context: &str,
    device: &Arc<Device>,
    create: CreateFn<B>,
    decl: BufferDecl<'static>,
) -> DeviceAddress {
    let buffer = create(device, decl).unwrap_or_else(|error| panic!("{context}: {error}"));
    buffer
        .device_address()
        .unwrap_or_else(|| panic!("{context}: no device address"))
}

fn map_roundtrip<B: MappableBuffer>(
    context: &str,
    device: &Arc<Device>,
    create: CreateFn<B>,
    decl: BufferDecl<'static>,
) {
    let buffer = create(device, decl).unwrap_or_else(|error| panic!("{context}: {error}"));
    let mut mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    mapped.as_mut_slice()[0] = 0x5A;
    assert_eq!(mapped.as_slice()[0], 0x5A, "{context}: read back");
    let buffer = mapped.unmap();
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map again: {error}"));
    assert_eq!(mapped.as_slice()[0], 0x5A, "{context}: read after remap");
    let _ = mapped.unmap();
}

trait BufferCase: Sync {
    fn name(&self) -> &'static str;

    fn create_drop(&self, context: &str, device: &Arc<Device>, decl: BufferDecl<'static>);

    fn device_address_of(
        &self,
        context: &str,
        device: &Arc<Device>,
        decl: BufferDecl<'static>,
    ) -> DeviceAddress;
}

trait HostBufferCase: BufferCase {
    fn map_roundtrip(&self, context: &str, device: &Arc<Device>, decl: BufferDecl<'static>);
}

struct KindCase<B> {
    name: &'static str,
    create: CreateFn<B>,
}

impl<B: AddressableBuffer> BufferCase for KindCase<B> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn create_drop(&self, context: &str, device: &Arc<Device>, decl: BufferDecl<'static>) {
        create_drop(context, device, self.create, decl)
    }

    fn device_address_of(
        &self,
        context: &str,
        device: &Arc<Device>,
        decl: BufferDecl<'static>,
    ) -> DeviceAddress {
        device_address_of(context, device, self.create, decl)
    }
}

impl<B: AddressableBuffer + MappableBuffer> HostBufferCase for KindCase<B> {
    fn map_roundtrip(&self, context: &str, device: &Arc<Device>, decl: BufferDecl<'static>) {
        map_roundtrip(context, device, self.create, decl)
    }
}

static GPU_CASE: KindCase<GpuBuffer> = KindCase {
    name: "gpu",
    create: create_gpu,
};
static UPLOAD_CASE: KindCase<HostBuffer> = KindCase {
    name: "upload",
    create: create_upload,
};
static DOWNLOAD_CASE: KindCase<HostBuffer> = KindCase {
    name: "download",
    create: create_download,
};
static SHARED_CASE: KindCase<SharedBuffer> = KindCase {
    name: "shared",
    create: create_shared,
};

static MEMORY_CASES: [&dyn BufferCase; 4] = [&GPU_CASE, &UPLOAD_CASE, &DOWNLOAD_CASE, &SHARED_CASE];
static HOST_CASES: [&dyn HostBufferCase; 3] = [&UPLOAD_CASE, &DOWNLOAD_CASE, &SHARED_CASE];

pub fn buffer_create_memory_usage_matrix(device: &Arc<Device>) {
    for case in MEMORY_CASES {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(BufferDecl::new(SIZE));
            let context = format!("{}/{usage_name}", case.name());
            case.create_drop(&context, device, decl);
        }
    }
}

pub fn buffer_map_unmap_host_memory(device: &Arc<Device>) {
    for case in HOST_CASES {
        for (address_name, with_address) in [("no_address", false), ("address", true)] {
            let mut decl = BufferDecl::new(SIZE).vertex();
            if with_address {
                decl = decl.address();
            }
            let context = format!("{}/{address_name}", case.name());
            case.map_roundtrip(&context, device, decl);
        }
    }
}

pub fn buffer_device_address(device: &Arc<Device>) {
    for case in MEMORY_CASES {
        for &(usage_name, usage) in &USAGES {
            let decl = usage(BufferDecl::new(SIZE)).address();
            let context = format!("{}/{usage_name}", case.name());
            let address = case.device_address_of(&context, device, decl);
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
