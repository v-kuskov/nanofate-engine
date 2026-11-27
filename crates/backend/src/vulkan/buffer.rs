use std::{
    ops::{Add, AddAssign, Deref, Sub, SubAssign},
    ptr::NonNull,
    sync::Arc,
};

use ash::vk;

use crate::{
    BackendError,
    vulkan::{BufferWrapper, Device, GpuMemoryBlock, GpuMemoryType, MemoryWrapper},
};

#[derive(Debug, Clone, Copy)]
pub struct BufferDecl<'a> {
    pub size: usize,
    pub usage: vk::BufferUsageFlags,
    pub memory: GpuMemoryType,
    pub name: Option<&'a str>,
}

impl<'a> BufferDecl<'a> {
    pub fn gpu(size: usize) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            memory: GpuMemoryType::FAST_DEVICE_ACCESS,
            name: None,
        }
    }

    pub fn upload(size: usize) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            memory: GpuMemoryType::UPLOAD,
            name: None,
        }
    }

    pub fn download(size: usize) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            memory: GpuMemoryType::DOWNLOAD,
            name: None,
        }
    }

    pub fn shared(size: usize) -> Self {
        Self {
            size,
            usage: vk::BufferUsageFlags::empty(),
            memory: GpuMemoryType::FAST_DEVICE_ACCESS | GpuMemoryType::HOST_ACCESS,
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
        self.memory |= GpuMemoryType::DEVICE_ADDRESS;
        self
    }

    #[must_use]
    fn build(&self) -> vk::BufferCreateInfo<'a> {
        vk::BufferCreateInfo::default()
            .size(self.size as _)
            .usage(self.usage)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceAddress(u64);

impl Deref for DeviceAddress {
    type Target = u64;

    fn deref(&self) -> &Self::Target {
        &self.0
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

pub struct Buffer {
    device: Arc<Device>,
    memory: Option<GpuMemoryBlock>,
    buffer: vk::Buffer,
    size: u64,
}

impl Buffer {
    #[must_use]
    pub fn map<T: Copy>(&mut self) -> Result<NonNull<T>, BackendError> {
        if let Some(memory) = &mut self.memory {
            let mapped = unsafe {
                memory.map(
                    gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device()),
                    0,
                    self.size as _,
                )
            }?
            .cast::<T>();
            Ok(mapped)
        } else {
            Err(BackendError::MemoryMapFailed)
        }
    }

    pub fn unmap(&mut self) {
        if let Some(memory) = &mut self.memory {
            unsafe { memory.unmap(gpu_alloc_ash::AshMemoryDevice::wrap(self.device.device())) };
        }
    }

    #[must_use]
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

impl Device {
    pub fn create_buffer(self: Arc<Self>, decl: BufferDecl) -> Result<Buffer, BackendError> {
        let buffer = BufferWrapper::new(self.device(), &decl.build())?;
        let memory_req = unsafe { self.device().get_buffer_memory_requirements(*buffer) };
        let memory = MemoryWrapper::new(
            &self,
            gpu_alloc::Request {
                size: decl.size as u64,
                align_mask: memory_req.alignment,
                usage: decl.memory,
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
}
