use std::{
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
    pub usage: vk::BufferUsageFlags,
    pub name: Option<&'a str>,
}

impl<'a> BufferDecl<'a> {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            name: None,
        }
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

/// Selects the host-visible memory preference for a [`HostBuffer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostBufferType {
    Download,
    Upload,
    Host,
}

impl HostBufferType {
    fn usage(self) -> gpu_alloc::UsageFlags {
        match self {
            Self::Download => gpu_alloc::UsageFlags::DOWNLOAD,
            Self::Upload => gpu_alloc::UsageFlags::UPLOAD,
            Self::Host => gpu_alloc::UsageFlags::HOST_ACCESS,
        }
    }
}

struct Buffer {
    device: Arc<Device>,
    memory: Option<GpuMemoryBlock>,
    buffer: vk::Buffer,
    size: u64,
}

impl Buffer {
    fn device_address(&self) -> Option<DeviceAddress> {
        match unsafe {
            self.device.device().get_buffer_device_address(
                &vk::BufferDeviceAddressInfo::default().buffer(self.buffer),
            )
        } {
            0 => None,
            address => Some(DeviceAddress(address)),
        }
    }

    fn map_memory<T>(&mut self) -> Result<NonNull<T>, BackendError> {
        match self.memory {
            Some(ref mut memory) => {
                let ptr = unsafe {
                    memory.map(
                        gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device()),
                        0,
                        self.size as usize,
                    )
                }?;
                Ok(ptr.cast::<T>())
            }
            _ => Err(BackendError::MemoryMapFailed),
        }
    }

    fn unmap_memory(&mut self) {
        if let Some(memory) = &mut self.memory {
            unsafe {
                memory.unmap(gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device()));
            }
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        if let Some(memory) = self.memory.take() {
            self.device.with_drop_list(|drop_list| {
                drop_list.add_memory(memory);
                drop_list.add_buffer(self.buffer);
            });
        }
    }
}

pub struct GpuBuffer {
    inner: Buffer,
}

pub struct HostBuffer {
    inner: Buffer,
}

pub struct SharedBuffer {
    inner: Buffer,
}

pub struct MappedHostBuffer<T: Copy> {
    inner: HostBuffer,
    ptr: NonNull<T>,
}

pub struct MappedSharedBuffer<T: Copy> {
    inner: SharedBuffer,
    ptr: NonNull<T>,
}

impl VulkanHandle for GpuBuffer {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.inner.buffer
    }
}

impl VulkanHandle for HostBuffer {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.inner.buffer
    }
}

impl VulkanHandle for SharedBuffer {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.inner.buffer
    }
}

impl<T: Copy> VulkanHandle for MappedHostBuffer<T> {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.inner.inner.buffer
    }
}

impl<T: Copy> VulkanHandle for MappedSharedBuffer<T> {
    type Target = vk::Buffer;

    fn handle(&self) -> Self::Target {
        self.inner.inner.buffer
    }
}

impl GpuBuffer {
    #[must_use]
    pub fn device_address(&self) -> Option<DeviceAddress> {
        self.inner.device_address()
    }
}

impl HostBuffer {
    #[must_use]
    pub fn device_address(&self) -> Option<DeviceAddress> {
        self.inner.device_address()
    }

    #[must_use]
    pub fn map<T: Copy>(mut self) -> Result<MappedHostBuffer<T>, BackendError> {
        let ptr = self.inner.map_memory::<T>()?;
        Ok(MappedHostBuffer { inner: self, ptr })
    }
}

impl SharedBuffer {
    #[must_use]
    pub fn device_address(&self) -> Option<DeviceAddress> {
        self.inner.device_address()
    }

    #[must_use]
    pub fn map<T: Copy>(mut self) -> Result<MappedSharedBuffer<T>, BackendError> {
        let ptr = self.inner.map_memory::<T>()?;
        Ok(MappedSharedBuffer { inner: self, ptr })
    }
}

impl<T: Copy> MappedHostBuffer<T> {
    pub fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr() as *const T
    }

    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.ptr.as_ptr()
    }

    pub fn unmap(self) -> HostBuffer {
        let MappedHostBuffer { mut inner, .. } = self;
        inner.inner.unmap_memory();
        inner
    }
}

impl<T: Copy> MappedSharedBuffer<T> {
    pub fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr() as *const T
    }

    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.ptr.as_ptr()
    }

    pub fn unmap(self) -> SharedBuffer {
        let MappedSharedBuffer { mut inner, .. } = self;
        inner.inner.unmap_memory();
        inner
    }
}

impl Device {
    fn create_buffer(
        self: &Arc<Self>,
        decl: BufferDecl,
        mut usage: gpu_alloc::UsageFlags,
    ) -> Result<Buffer, BackendError> {
        let buffer = BufferWrapper::new(self.device(), &decl.build())?;
        if let Some(name) = decl.name {
            self.set_name(*buffer, name);
        }
        let memory_req = unsafe { self.device().get_buffer_memory_requirements(*buffer) };
        if decl
            .usage
            .contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
        {
            usage |= gpu_alloc::UsageFlags::DEVICE_ADDRESS;
        }
        let memory = MemoryWrapper::new(
            &self,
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
            memory: Some(memory.take()),
            buffer: buffer.take(),
            size: decl.size as u64,
        })
    }

    pub fn create_gpu_buffer(
        self: &Arc<Self>,
        decl: BufferDecl,
    ) -> Result<GpuBuffer, BackendError> {
        let inner = self.create_buffer(decl, gpu_alloc::UsageFlags::FAST_DEVICE_ACCESS)?;
        Ok(GpuBuffer { inner })
    }

    pub fn create_host_buffer(
        self: &Arc<Self>,
        decl: BufferDecl,
        host: HostBufferType,
    ) -> Result<HostBuffer, BackendError> {
        let inner = self.create_buffer(decl, host.usage())?;
        Ok(HostBuffer { inner })
    }

    pub fn create_shared_buffer(
        self: &Arc<Self>,
        decl: BufferDecl,
    ) -> Result<SharedBuffer, BackendError> {
        let inner = self.create_buffer(
            decl,
            gpu_alloc::UsageFlags::FAST_DEVICE_ACCESS | gpu_alloc::UsageFlags::HOST_ACCESS,
        )?;
        Ok(SharedBuffer { inner })
    }
}
