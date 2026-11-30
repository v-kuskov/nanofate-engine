use std::{
    mem::ManuallyDrop,
    ops::{Add, AddAssign, Sub, SubAssign},
    ptr::NonNull,
    sync::Arc,
};

use ash::vk;

use crate::{
    BackendError,
    vulkan::{
        Device, GpuMemoryBlock, VulkanHandle, wrapper::BufferWrapper, wrapper::MemoryWrapper,
    },
};

#[derive(Debug, Clone, Copy)]
pub struct BufferDecl<'a> {
    pub size: usize,
    pub ty: BufferType,
    pub usage: vk::BufferUsageFlags,
    pub name: Option<&'a str>,
}

impl<'a> BufferDecl<'a> {
    fn new(size: usize, ty: BufferType) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            ty,
            name: None,
        }
    }

    pub fn gpu(size: usize) -> Self {
        Self::new(size, BufferType::Device)
    }

    pub fn download(size: usize) -> Self {
        Self::new(size, BufferType::Download)
    }

    pub fn upload(size: usize) -> Self {
        Self::new(size, BufferType::Upload)
    }

    pub fn shared(size: usize) -> Self {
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
pub enum BufferType {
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

pub struct Buffer {
    device: Arc<Device>,
    memory: ManuallyDrop<GpuMemoryBlock>,
    buffer: vk::Buffer,
    size: u64,
}

impl Buffer {
    pub fn device_address(&self) -> Option<DeviceAddress> {
        match unsafe {
            self.device.device().get_buffer_device_address(
                &vk::BufferDeviceAddressInfo::default().buffer(self.buffer),
            )
        } {
            0 => None,
            address => Some(DeviceAddress(address)),
        }
    }

    pub fn map<T: Copy>(&mut self) -> Result<NonNull<T>, BackendError> {
        let type_size = size_of::<T>();
        let size = self.size as usize;
        if type_size == 0 || !size.is_multiple_of(type_size) {
            return Err(BackendError::MapTypeSizeMismatch {
                buffer_size: size,
                type_size,
            });
        }
        let ptr = unsafe {
            self.memory.map(
                gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device()),
                0,
                size,
            )
        }?;
        Ok(ptr.cast::<T>())
    }

    pub fn unmap(&mut self) {
        unsafe {
            self.memory
                .unmap(gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device()));
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let memory = unsafe { ManuallyDrop::take(&mut self.memory) };
        self.device.with_drop_list(|drop_list| {
            drop_list.add_memory(memory);
            drop_list.add_buffer(self.buffer);
        });
    }
}

impl VulkanHandle for Buffer {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.buffer
    }
}

impl Device {
    pub fn create_buffer(self: &Arc<Self>, decl: BufferDecl) -> Result<Buffer, BackendError> {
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

        Ok(Buffer {
            device: self.clone(),
            memory: ManuallyDrop::new(memory.take()),
            buffer: buffer.take(),
            size: decl.size as u64,
        })
    }
}
