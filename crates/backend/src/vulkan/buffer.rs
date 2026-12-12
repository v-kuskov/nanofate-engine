// SPDX-License-Identifier: GPL-3.0-or-later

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
        DeferredDestruction, GpuMemoryBlock, GraphicsDevice,
        wrapper::{BufferWrapper, MemoryWrapper},
    },
};

decl_handle!(
    /// Names a buffer living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a buffer destroyed through
    /// [`GraphicsDevice::destroy_buffer`] is freed by Deferred Destruction, and the handle names nothing
    /// once the slot is reused.
    pub struct BufferHandle
);

pub(crate) type BufferPool = SparsePool<BufferHandle, vk::Buffer>;
pub(crate) type BufferDataPool = SparseMap<BufferHandle, BufferData>;

/// A region of one buffer, as a Descriptor or a copy addresses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferSlice {
    /// The buffer the region lies in.
    pub buffer: BufferHandle,
    /// Byte offset of the region from the start of the buffer.
    pub offset: u32,
    /// Size of the region in bytes.
    pub size: u32,
}

impl BufferSlice {
    /// The whole of `buffer`: `size` bytes from its start.
    #[must_use]
    pub fn whole(buffer: BufferHandle, size: u32) -> Self {
        Self {
            buffer,
            offset: 0,
            size,
        }
    }
}

/// What a buffer is created from: its size, where its memory lives, and what it is used for.
///
/// Start from one of the four placements -- [`device`](BufferDecl::device), [`upload`](BufferDecl::upload),
/// [`download`](BufferDecl::download), [`shared`](BufferDecl::shared) -- and chain the usages the
/// buffer needs. A placement carries the usage it cannot work without: an upload Buffer is a copy
/// source, a download Buffer is a copy destination, and a shared Buffer has a Device Address. A Gpu
/// Buffer starts with no usage, and a declaration without one is rejected, because no part of the
/// Gpu could touch it.
///
/// # Examples
///
/// ```no_run
/// use backend::BufferDecl;
///
/// let storage = BufferDecl::device(4096).storage().address().name("storage");
/// let upload = BufferDecl::upload(4096).storage();
/// # let _ = (storage, upload);
/// ```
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

    /// Declares a Gpu Buffer of `size` bytes: device-local memory only the Gpu accesses.
    #[must_use]
    pub fn device(size: u32) -> Self {
        Self::new(size, BufferType::Device)
    }

    /// Declares a Host Buffer of `size` bytes the Gpu writes and the host reads.
    ///
    /// The declaration includes transfer-destination usage, so a copy fills it.
    #[must_use]
    pub fn download(size: u32) -> Self {
        Self::new(size, BufferType::Download).transfer_dst()
    }

    /// Declares a Host Buffer of `size` bytes the host writes and the Gpu reads.
    ///
    /// The declaration includes transfer-source usage, so a copy reads it.
    #[must_use]
    pub fn upload(size: u32) -> Self {
        Self::new(size, BufferType::Upload).transfer_src()
    }

    /// Declares a Shared Buffer of `size` bytes: host-mappable and shader-addressable at once.
    ///
    /// The declaration includes shader device address usage, so a shader reaches it by
    /// [`DeviceAddress`].
    #[must_use]
    pub fn shared(size: u32) -> Self {
        Self::new(size, BufferType::Shared).address()
    }

    /// Names the buffer, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// Adds storage usage, so a shader reads or writes the buffer through a Descriptor.
    #[must_use]
    pub fn storage(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::STORAGE_BUFFER;
        self
    }

    /// Adds uniform usage, so a shader reads the buffer as a uniform block.
    #[must_use]
    pub fn uniform(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        self
    }

    /// Adds transfer source usage, so a copy reads the buffer.
    #[must_use]
    pub fn transfer_src(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::TRANSFER_SRC;
        self
    }

    /// Adds transfer destination usage, so a copy writes the buffer.
    #[must_use]
    pub fn transfer_dst(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::TRANSFER_DST;
        self
    }

    /// Adds indirect usage, so a Draw Call reads its parameters from it.
    #[must_use]
    pub fn indirect(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        self
    }

    /// Adds shader device address usage, so [`GraphicsDevice::buffer_address`] can return its Device Address.
    #[must_use]
    pub fn address(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        self
    }

    /// Adds Acceleration Structure storage usage, so an Acceleration Structure is held in it.
    ///
    /// The storage is taken from [`GraphicsDevice::acceleration_structure_storage`], which names the
    /// buffer an Acceleration Structure already lives in. The structure is addressed by its Device
    /// Address, so this usage includes [`address`](BufferDecl::address).
    #[must_use]
    pub fn acceleration_structure(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR
            | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        self
    }

    /// Adds Acceleration Structure build-input usage, so an Acceleration Structure build reads
    /// vertices, indices or instances from it.
    ///
    /// The build addresses the buffer by its Device Address, so this usage includes
    /// [`address`](BufferDecl::address).
    #[must_use]
    pub fn acceleration_structure_input(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR
            | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        self
    }

    /// Adds Shader Binding Table usage, so a Ray Tracing Pipeline's Shader Groups are held in it.
    ///
    /// The table is addressed by its Device Address, so this usage includes
    /// [`address`](BufferDecl::address).
    #[must_use]
    pub fn shader_binding_table(mut self) -> Self {
        self.usage |= vk::BufferUsageFlags::SHADER_BINDING_TABLE_KHR
            | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        self
    }

    fn build(&self) -> vk::BufferCreateInfo<'a> {
        vk::BufferCreateInfo::default()
            .size(self.size as _)
            .usage(self.usage)
    }
}

/// The location of buffer data in shader address space.
///
/// Offsets add and subtract in bytes, and subtracting two addresses gives the byte distance
/// between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceAddress(u64);

impl DeviceAddress {
    pub(crate) fn new(address: u64) -> Self {
        Self(address)
    }

    /// Returns the raw address.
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
    mapped: bool,
}

impl BufferData {
    pub(crate) unsafe fn dispose(mut self, deferred: &mut DeferredDestruction) {
        // SAFETY: `self` is consumed, so the block is moved out of its `ManuallyDrop` exactly
        // once and no destructor of `BufferData` reads it again. The caller of this `unsafe fn`
        // owns the buffer and must not use its memory afterwards.
        deferred.add_memory(unsafe { ManuallyDrop::take(&mut self.memory) });
    }
}

impl GraphicsDevice {
    /// Creates a buffer from its declaration and binds memory to it.
    ///
    /// # Errors
    ///
    /// [`BackendError::OutOfDeviceMemory`] or [`BackendError::OutOfHostMemory`] when the placement
    /// has no memory left, [`BackendError::NoCompatibleMemory`] when no memory type of the Gpu suits
    /// the declared usages, and [`BackendError::TooManyObjects`] when the Gpu refuses another
    /// buffer.
    ///
    /// # Panics
    ///
    /// When the declared size is zero, or when no usage was chained: a buffer nothing can use is a
    /// programming error.
    pub fn create_buffer(&self, decl: BufferDecl) -> Result<BufferHandle, BackendError> {
        assert!(decl.size > 0, "buffer size must be more than 0");
        assert!(!decl.usage.is_empty(), "buffer usage must not be empty");
        let buffer = BufferWrapper::new(self.raw(), &decl.build())?;
        if let Some(name) = decl.name {
            self.set_name(*buffer, name);
        }
        // SAFETY: `buffer` is a `BufferWrapper` that `BufferWrapper::new` created on
        // `self.raw()` and that has not been taken yet, so it holds a live handle of this device.
        let memory_req = unsafe { self.raw().get_buffer_memory_requirements(*buffer) };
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
        // SAFETY: `buffer` is still held by its wrapper, so its handle is live, and `memory` is
        // a block `MemoryWrapper::new` allocated on this device for the size and memory type bits
        // of `memory_req`, so the binding satisfies the requirements the driver reported.
        unsafe {
            self.raw()
                .bind_buffer_memory(*buffer, *memory.memory(), memory.offset())
        }
        .map_err(BackendError::from_vk)?;
        let address = decl
            .usage
            .contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .then(|| unsafe {
                // SAFETY: this branch runs only when the declaration carries
                // `SHADER_DEVICE_ADDRESS`, which is the usage the buffer was created with, and
                // `buffer` is still held by its wrapper, so the handle is live.
                let info = vk::BufferDeviceAddressInfo::default().buffer(*buffer);
                DeviceAddress::new(self.raw().get_buffer_device_address(&info))
            });

        let mut pools = self.pools.write();
        let handle = pools.buffers.insert(buffer.take());
        pools.buffer_data.insert(
            handle,
            BufferData {
                memory: ManuallyDrop::new(memory.take()),
                size: decl.size,
                address,
                mapped: false,
            },
        );
        Ok(handle)
    }

    /// Returns the Device Address of a buffer created with [`BufferDecl::address`].
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when the handle names no live buffer.
    ///
    /// # Panics
    ///
    /// When the buffer was created without [`BufferDecl::address`]: it has no address the shaders
    /// could use, so asking for one is a programming error.
    pub fn buffer_address(&self, handle: BufferHandle) -> Result<DeviceAddress, BackendError> {
        let pools = self.pools.read();
        let data = pools
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        Ok(data
            .address
            .expect("buffer address requires BufferDecl::address"))
    }

    /// Destroys a buffer through Deferred Destruction.
    ///
    /// The memory and the buffer are freed once the Gpu has finished the work that could use them.
    /// An invalid handle is ignored.
    pub fn destroy_buffer(&self, handle: BufferHandle) {
        self.buffers_to_destroy.lock().insert(handle);
    }

    /// Maps a Host or Shared Buffer for host access and returns a pointer to its contents as `T`.
    ///
    /// The mapping lasts until [`unmap_buffer`](GraphicsDevice::unmap_buffer). The buffer holds at least
    /// one `T`, so the pointer can be read or written as `T` until then.
    ///
    /// The whole buffer is invalidated when it is mapped, so the host reads what the Gpu wrote
    /// before the mapping even when the memory is not host coherent.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when the handle names no live buffer,
    /// [`BackendError::MapTypeSizeMismatch`] when `T` is larger than the buffer, and
    /// [`BackendError::MemoryMapFailed`] when the memory cannot be mapped.
    ///
    /// # Panics
    ///
    /// When `T` is a zero-sized type, or when the buffer is already mapped.
    pub fn map_buffer<T: Copy>(&self, handle: BufferHandle) -> Result<NonNull<T>, BackendError> {
        assert!(
            mem::size_of::<T>() > 0,
            "size of given type must be more than 0"
        );
        let mut pools = self.pools.write();
        let data = pools
            .buffer_data
            .get_mut(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        if mem::size_of::<T>() > data.size as usize {
            return Err(BackendError::MapTypeSizeMismatch {
                buffer_size: data.size as usize,
                type_size: mem::size_of::<T>(),
            });
        }
        // SAFETY: `data.memory` is a block this device's allocator handed out for this buffer,
        // and the mapped range is offset zero and the buffer size, which is the whole block, so
        // the range lies inside the allocation. The `mapped` flag records the mapping so
        // `unmap_buffer` flushes and releases it exactly once.
        let ptr = unsafe {
            data.memory.map(
                gpu_alloc_ash::AshMemoryDevice::wrap(&self.device),
                0,
                data.size as _,
            )
        }?;
        // SAFETY: the mapping was just created above, so the block is mapped, and the range is
        // offset zero and the buffer size, which lies inside the allocation.
        unsafe {
            data.memory.invalidate_range(
                gpu_alloc_ash::AshMemoryDevice::wrap(&self.device),
                0,
                data.size.into(),
            )
        }?;
        data.mapped = true;
        Ok(ptr.cast::<T>())
    }

    /// Ends the host mapping of a buffer.
    ///
    /// The whole buffer is flushed when it is unmapped, so the Gpu reads what the host wrote even
    /// when the memory is not host coherent. A buffer that is not mapped is left as it is.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when the handle names no live buffer.
    pub fn unmap_buffer(&self, handle: BufferHandle) -> Result<(), BackendError> {
        let mut pools = self.pools.write();
        let data = pools
            .buffer_data
            .get_mut(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?;
        if data.mapped {
            // SAFETY: `data.mapped` is true, so `map_buffer` created a mapping of this block
            // and it has not been released yet, and the flushed range is offset zero and the
            // buffer size, which lies inside the allocation.
            unsafe {
                data.memory.flush_range(
                    gpu_alloc_ash::AshMemoryDevice::wrap(&self.device),
                    0,
                    data.size.into(),
                )
            }?;
            // SAFETY: `data.mapped` is true, so the block holds the mapping `map_buffer`
            // created and this releases it once; the flag is cleared right after, so the same
            // mapping is never released twice.
            unsafe {
                data.memory
                    .unmap(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device))
            };
            data.mapped = false;
        }
        Ok(())
    }
}
