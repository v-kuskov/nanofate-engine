use std::{
    mem::{self, ManuallyDrop},
    ops::{Add, AddAssign, Sub, SubAssign},
    ptr::NonNull,
};

use ash::vk;
use containers::{SparseMap, SparsePool, decl_handle};

use crate::{
    BackendError,
    vulkan::{
        Device, DropList, GpuMemoryBlock,
        wrapper::{BufferWrapper, MemoryWrapper},
    },
};

decl_handle!(pub struct BufferHandle);

pub(crate) type BufferPool = SparsePool<BufferHandle, vk::Buffer>;
pub(crate) type BufferDataPool = SparseMap<BufferHandle, BufferData>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferSlice {
    pub buffer: BufferHandle,
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct BufferDecl<'a> {
    size: u32,
    ty: BufferType,
    usage: vk::BufferUsageFlags,
    name: Option<&'a str>,
}

impl<'a> BufferDecl<'a> {
    fn new(size: u32, ty: BufferType) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            ty,
            name: None,
        }
    }

    #[must_use]
    pub fn gpu(size: u32) -> Self {
        Self::new(size, BufferType::Device)
    }

    #[must_use]
    pub fn download(size: u32) -> Self {
        Self::new(size, BufferType::Download)
    }

    #[must_use]
    pub fn upload(size: u32) -> Self {
        Self::new(size, BufferType::Upload)
    }

    #[must_use]
    pub fn shared(size: u32) -> Self {
        Self::new(size, BufferType::Shared)
    }

    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    #[must_use]
    pub fn storage(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::STORAGE_BUFFER;
        self
    }

    #[must_use]
    pub fn uniform(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        self
    }

    #[must_use]
    pub fn vertex(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::VERTEX_BUFFER;
        self
    }

    #[must_use]
    pub fn index(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::INDEX_BUFFER;
        self
    }

    #[must_use]
    pub fn indirect(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        self
    }

    #[must_use]
    pub fn address(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        self
    }

    fn build(&self) -> vk::BufferCreateInfo<'a> {
        vk::BufferCreateInfo::default()
            .size(self.size as _)
            .usage(self.usage)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceAddress(u64);

impl DeviceAddress {
    pub(crate) fn new(address: u64) -> Self {
        Self(address)
    }

    #[must_use]
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl Add<u64> for DeviceAddress {
    type Output = Self;

    fn add(self, offset: u64) -> Self::Output {
        Self(self.0 + offset)
    }
}

impl AddAssign<u64> for DeviceAddress {
    fn add_assign(&mut self, offset: u64) {
        self.0 += offset;
    }
}

impl Sub<u64> for DeviceAddress {
    type Output = Self;

    fn sub(self, offset: u64) -> Self::Output {
        Self(self.0 - offset)
    }
}

impl Sub for DeviceAddress {
    type Output = u64;

    fn sub(self, other: Self) -> Self::Output {
        self.0 - other.0
    }
}

impl SubAssign<u64> for DeviceAddress {
    fn sub_assign(&mut self, offset: u64) {
        self.0 -= offset;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BufferType {
    Device,
    Shared,
    Download,
    Upload,
}

impl From<BufferType> for gpu_alloc::UsageFlags {
    fn from(value: BufferType) -> Self {
        match value {
            BufferType::Download => Self::DOWNLOAD,
            BufferType::Upload => Self::UPLOAD,
            BufferType::Shared => Self::FAST_DEVICE_ACCESS | gpu_alloc::UsageFlags::HOST_ACCESS,
            BufferType::Device => Self::FAST_DEVICE_ACCESS,
        }
    }
}

pub(crate) struct BufferData {
    memory: ManuallyDrop<GpuMemoryBlock>,
    pub size: u32,
    pub address: Option<DeviceAddress>,
}

impl BufferData {
    pub(crate) unsafe fn dispose(mut self, drop_list: &mut DropList) {
        drop_list.add_memory(unsafe { ManuallyDrop::take(&mut self.memory) });
    }
}

impl Device {
    pub fn create_buffer(&self, decl: BufferDecl) -> Result<BufferHandle, BackendError> {
        assert!(decl.size > 0, "buffer size must be more than 0");
        assert!(!decl.usage.is_empty(), "buffer usage must not be empty");
        let buffer = BufferWrapper::new(self.device(), &decl.build())?;
        if let Some(name) = decl.name {
            self.set_name(*buffer, name);
        }
        let memory_req = unsafe { self.device().get_buffer_memory_requirements(*buffer) };
        let mut usage = decl.ty.into();
        if decl
            .usage
            .contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
        {
            usage |= gpu_alloc::UsageFlags::DEVICE_ADDRESS;
        }
        let memory = MemoryWrapper::new(
            self,
            gpu_alloc::Request {
                size: decl.size as u64,
                align_mask: memory_req.alignment,
                usage,
                memory_types: memory_req.memory_type_bits,
            },
        )?;
        unsafe {
            self.device()
                .bind_buffer_memory(*buffer, *memory.memory(), memory.offset())
        }?;
        let address = decl
            .usage
            .contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .then(|| unsafe {
                let info = vk::BufferDeviceAddressInfo::default().buffer(*buffer);
                DeviceAddress::new(self.device().get_buffer_device_address(&info))
            });

        let handle = self.buffers.write().insert(buffer.take());
        self.buffer_data.write().insert(
            handle,
            BufferData {
                memory: ManuallyDrop::new(memory.take()),
                size: decl.size,
                address,
            },
        );
        Ok(handle)
    }

    pub fn buffer_address(&self, handle: BufferHandle) -> Result<DeviceAddress, BackendError> {
        let buffer_data = self.buffer_data.read();
        let data = buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        Ok(data
            .address
            .expect("buffer address requires BufferDecl::address"))
    }

    pub fn destroy_buffer(&self, handle: BufferHandle) {
        self.buffers_to_destroy.lock().insert(handle);
    }

    pub fn map_buffer<T: Copy>(&self, handle: BufferHandle) -> Result<NonNull<T>, BackendError> {
        assert!(
            mem::size_of::<T>() > 0,
            "size of given type must be more than 0"
        );
        let mut buffer_data = self.buffer_data.write();
        let data = buffer_data
            .get_mut(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        if mem::size_of::<T>() > data.size as usize {
            return Err(BackendError::MapTypeSizeMismatch {
                buffer_size: data.size as usize,
                type_size: mem::size_of::<T>(),
            });
        }
        let ptr = unsafe {
            data.memory.map(
                gpu_alloc_ash::AshMemoryDevice::wrap(&self.device),
                0,
                data.size as _,
            )
        }?;
        Ok(ptr.cast::<T>())
    }

    pub fn unmap_buffer(&self, handle: BufferHandle) -> Result<(), BackendError> {
        let mut buffer_data = self.buffer_data.write();
        let data = buffer_data
            .get_mut(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        unsafe {
            data.memory
                .unmap(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device))
        };
        Ok(())
    }
}
