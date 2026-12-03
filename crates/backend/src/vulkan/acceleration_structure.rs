use std::{mem, slice};

use ash::vk;
use containers::{SparsePool, decl_handle};
use nalgebra::Matrix4;

use crate::{
    BackendError,
    error::VkResultExt,
    vulkan::{
        BufferDataPool, BufferDecl, BufferHandle, BufferSlice, DeferredDestruction, DeviceAddress,
        GraphicsDevice,
    },
};

decl_handle!(
    /// Names an Acceleration Structure living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: an Acceleration Structure destroyed through
    /// [`GraphicsDevice::destroy_acceleration_structure`] is freed by Deferred Destruction, and the
    /// handle names nothing once the slot is reused.
    pub struct AccelerationStructureHandle
);

pub(crate) type AccelerationStructurePool =
    SparsePool<AccelerationStructureHandle, AccelerationStructure>;

/// One instance of an Acceleration Structure inside a top-level Acceleration Structure.
///
/// A Host Buffer of instances is written by mapping it as this type: the layout is the one the Gpu
/// reads instance records in, so a slice of them is what
/// [`AccelerationStructureDecl::instances`] takes.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{AccelerationStructureInstance, DeviceAddress};
/// use nalgebra::Matrix4;
///
/// # let address: DeviceAddress = unimplemented!();
/// let instance = AccelerationStructureInstance::new(
///     Matrix4::new_translation(&nalgebra::Vector3::new(0.0, 0.0, -10.0)),
///     address,
/// )
/// .custom_index(3);
/// # let _ = instance;
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AccelerationStructureInstance {
    transform: [[f32; 4]; 3],
    instance_custom_index_and_mask: u32,
    shader_binding_table_record_offset_and_flags: u32,
    acceleration_structure: u64,
}

const INSTANCE_CUSTOM_INDEX_BITS: u32 = 24;

/// The texel layout of the positions an Acceleration Structure reads.
///
/// These are the layouts the Gpu accepts for triangle geometry; a vertex is always the first
/// attribute of the vertex it is read from, so the stride can pack it among others.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::VertexFormat;
///
/// let half_positions = VertexFormat::Float16x3.size();
/// # let _ = half_positions;
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VertexFormat {
    /// Three `f32` components.
    Float32x3,
    /// Two `f32` components.
    Float32x2,
    /// Three `f16` components.
    Float16x3,
    /// Two `f16` components.
    Float16x2,
    /// Four `i16` components normalized to the range of the format.
    Snorm16x4,
    /// Two `i16` components normalized to the range of the format.
    Snorm16x2,
}

impl VertexFormat {
    /// The size of one position in bytes.
    #[must_use]
    pub fn size(self) -> u32 {
        match self {
            Self::Float32x3 => 12,
            Self::Float32x2 | Self::Snorm16x4 => 8,
            Self::Float16x3 => 6,
            Self::Float16x2 | Self::Snorm16x2 => 4,
        }
    }

    fn to_vk(self) -> vk::Format {
        match self {
            Self::Float32x3 => vk::Format::R32G32B32_SFLOAT,
            Self::Float32x2 => vk::Format::R32G32_SFLOAT,
            Self::Float16x3 => vk::Format::R16G16B16_SFLOAT,
            Self::Float16x2 => vk::Format::R16G16_SFLOAT,
            Self::Snorm16x4 => vk::Format::R16G16B16A16_SNORM,
            Self::Snorm16x2 => vk::Format::R16G16_SNORM,
        }
    }
}

impl AccelerationStructureInstance {
    /// Declares an instance of the Acceleration Structure at `address`, placed by `transform`.
    ///
    /// The transform is affine: its last row is dropped, and its last column is the translation.
    #[must_use]
    pub fn new(transform: Matrix4<f32>, address: DeviceAddress) -> Self {
        Self {
            transform: [
                [
                    transform[(0, 0)],
                    transform[(0, 1)],
                    transform[(0, 2)],
                    transform[(0, 3)],
                ],
                [
                    transform[(1, 0)],
                    transform[(1, 1)],
                    transform[(1, 2)],
                    transform[(1, 3)],
                ],
                [
                    transform[(2, 0)],
                    transform[(2, 1)],
                    transform[(2, 2)],
                    transform[(2, 3)],
                ],
            ],
            instance_custom_index_and_mask: 0xff << INSTANCE_CUSTOM_INDEX_BITS,
            shader_binding_table_record_offset_and_flags: 0,
            acceleration_structure: address.as_u64(),
        }
    }

    /// Sets the index the shader reads back for this instance, over the low 24 bits.
    #[must_use]
    pub fn custom_index(mut self, index: u32) -> Self {
        assert!(
            index < 1 << INSTANCE_CUSTOM_INDEX_BITS,
            "instance custom index must fit in 24 bits"
        );
        self.instance_custom_index_and_mask = (self.instance_custom_index_and_mask
            & !((1 << INSTANCE_CUSTOM_INDEX_BITS) - 1))
            | index;
        self
    }

    /// Sets the mask that selects which rays can hit the instance, over the high 8 bits.
    #[must_use]
    pub fn mask(mut self, mask: u8) -> Self {
        self.instance_custom_index_and_mask = (self.instance_custom_index_and_mask
            & ((1 << INSTANCE_CUSTOM_INDEX_BITS) - 1))
            | ((mask as u32) << INSTANCE_CUSTOM_INDEX_BITS);
        self
    }

    /// Selects the Shader Binding Table record a hit on this instance starts from.
    #[must_use]
    pub fn shader_binding_table_record(mut self, record: u32) -> Self {
        assert!(
            record < 1 << INSTANCE_CUSTOM_INDEX_BITS,
            "shader binding table record offset must fit in 24 bits"
        );
        self.shader_binding_table_record_offset_and_flags = (self
            .shader_binding_table_record_offset_and_flags
            & !((1 << INSTANCE_CUSTOM_INDEX_BITS) - 1))
            | record;
        self
    }

    /// Stops the Gpu from culling back faces of this instance's triangles.
    #[must_use]
    pub fn cull_disabled(self, disabled: bool) -> Self {
        self.flag(
            vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE,
            disabled,
        )
    }

    /// Makes every hit on this instance opaque, so no any-hit shader runs for it.
    #[must_use]
    pub fn force_opaque(self, opaque: bool) -> Self {
        self.flag(vk::GeometryInstanceFlagsKHR::FORCE_OPAQUE, opaque)
    }

    fn flag(mut self, flag: vk::GeometryInstanceFlagsKHR, set: bool) -> Self {
        let flags = self.shader_binding_table_record_offset_and_flags >> INSTANCE_CUSTOM_INDEX_BITS;
        let flags = if set {
            flags | flag.as_raw()
        } else {
            flags & !flag.as_raw()
        };
        self.shader_binding_table_record_offset_and_flags = (self
            .shader_binding_table_record_offset_and_flags
            & ((1 << INSTANCE_CUSTOM_INDEX_BITS) - 1))
            | (flags << INSTANCE_CUSTOM_INDEX_BITS);
        self
    }
}

/// The geometry an Acceleration Structure holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Geometry {
    Triangles {
        vertices: BufferSlice,
        vertex_format: VertexFormat,
        vertex_stride: u32,
        vertex_count: u32,
        indices: BufferSlice,
    },
    Instances {
        instances: BufferSlice,
    },
}

impl Geometry {
    pub(crate) fn primitive_count(self) -> u32 {
        match self {
            Geometry::Triangles { indices, .. } => indices.size / mem::size_of::<u32>() as u32 / 3,
            Geometry::Instances { instances } => {
                instances.size / mem::size_of::<AccelerationStructureInstance>() as u32
            }
        }
    }

    pub(crate) fn ty(self) -> vk::AccelerationStructureTypeKHR {
        match self {
            Geometry::Triangles { .. } => vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL,
            Geometry::Instances { .. } => vk::AccelerationStructureTypeKHR::TOP_LEVEL,
        }
    }
}

fn slice_address(buffers: &BufferDataPool, slice: BufferSlice) -> Result<u64, BackendError> {
    let data = buffers
        .get(slice.buffer)
        .ok_or(BackendError::InvalidBufferHandle(slice.buffer))?;
    Ok(data
        .address
        .expect("acceleration structure geometry requires BufferDecl::acceleration_structure_input")
        .as_u64()
        + slice.offset as u64)
}

pub(crate) fn geometry_info(
    geometry: Geometry,
    buffers: &BufferDataPool,
) -> Result<vk::AccelerationStructureGeometryKHR<'static>, BackendError> {
    Ok(match geometry {
        Geometry::Triangles {
            vertices,
            vertex_format,
            vertex_stride,
            vertex_count,
            indices,
        } => {
            let vertex_data = vk::DeviceOrHostAddressConstKHR {
                device_address: slice_address(buffers, vertices)?,
            };
            let index_data = vk::DeviceOrHostAddressConstKHR {
                device_address: slice_address(buffers, indices)?,
            };
            vk::AccelerationStructureGeometryKHR::default()
                .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
                .geometry(vk::AccelerationStructureGeometryDataKHR {
                    triangles: vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                        .vertex_format(vertex_format.to_vk())
                        .vertex_data(vertex_data)
                        .vertex_stride(vertex_stride as _)
                        .max_vertex(vertex_count - 1)
                        .index_type(vk::IndexType::UINT32)
                        .index_data(index_data),
                })
        }
        Geometry::Instances { instances } => vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                instances: vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
                    vk::DeviceOrHostAddressConstKHR {
                        device_address: slice_address(buffers, instances)?,
                    },
                ),
            }),
    })
}

/// What an Acceleration Structure is built from.
///
/// Start from [`triangles`](AccelerationStructureDecl::triangles) for a bottom-level structure or
/// [`instances`](AccelerationStructureDecl::instances) for a top-level one, then chain the options
/// the geometry needs. The geometry is read again on every
/// [`build`](crate::vulkan::CommandBuffer::build_acceleration_structure), so a buffer whose
/// contents change between builds updates the structure without a new declaration.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{AccelerationStructureDecl, BufferSlice};
///
/// # let vertices: BufferSlice = unimplemented!();
/// # let indices: BufferSlice = unimplemented!();
/// # let instances: BufferSlice = unimplemented!();
/// let mesh = AccelerationStructureDecl::triangles(vertices, 3000, indices).stride(32);
/// let scene = AccelerationStructureDecl::instances(instances);
/// # let _ = (mesh, scene);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct AccelerationStructureDecl<'a> {
    geometry: Geometry,
    name: Option<&'a str>,
}

impl<'a> AccelerationStructureDecl<'a> {
    /// Declares a bottom-level Acceleration Structure of triangles read from `vertices`.
    ///
    /// Triangles are always indexed: every three `u32` indices in `indices` are one triangle, and
    /// `vertex_count` bounds the vertex indices the buffer holds. Vertices are
    /// [`Float32x3`](VertexFormat::Float32x3) positions by default; change the layout with
    /// [`vertex_format`](AccelerationStructureDecl::vertex_format).
    ///
    /// # Panics
    ///
    /// When `vertex_count` is zero, and when `indices` does not hold a whole number of triangles.
    #[must_use]
    pub fn triangles(vertices: BufferSlice, vertex_count: u32, indices: BufferSlice) -> Self {
        assert!(
            vertex_count > 0,
            "acceleration structure triangles require at least one vertex"
        );
        assert!(
            indices
                .size
                .is_multiple_of(mem::size_of::<u32>() as u32 * 3),
            "acceleration structure indices require a size that is a multiple of three indices"
        );
        let vertex_format = VertexFormat::Float32x3;
        Self {
            geometry: Geometry::Triangles {
                vertices,
                vertex_format,
                vertex_stride: vertex_format.size(),
                vertex_count,
                indices,
            },
            name: None,
        }
    }

    /// Reads positions in `format`, and sets the stride between vertices to its size.
    ///
    /// # Panics
    ///
    /// When the declaration holds instances rather than triangles.
    #[must_use]
    pub fn vertex_format(mut self, format: VertexFormat) -> Self {
        match &mut self.geometry {
            Geometry::Triangles {
                vertex_format,
                vertex_stride,
                ..
            } => {
                *vertex_format = format;
                *vertex_stride = format.size();
            }
            Geometry::Instances { .. } => {
                panic!("acceleration structure instances take no vertex format")
            }
        }
        self
    }

    /// Sets the byte stride between vertices, for positions packed among other attributes.
    ///
    /// # Panics
    ///
    /// When the declaration holds instances rather than triangles, or when `stride` is smaller than
    /// one position.
    #[must_use]
    pub fn stride(mut self, stride: u32) -> Self {
        match &mut self.geometry {
            Geometry::Triangles {
                vertex_format,
                vertex_stride,
                ..
            } => {
                assert!(
                    stride >= vertex_format.size(),
                    "acceleration structure vertex stride must hold a whole position"
                );
                *vertex_stride = stride;
            }
            Geometry::Instances { .. } => {
                panic!("acceleration structure instances take no vertex stride")
            }
        }
        self
    }

    /// Declares a top-level Acceleration Structure of instances read from `instances`.
    ///
    /// The slice holds whole [`AccelerationStructureInstance`] records, so its size decides how many
    /// instances the structure holds.
    ///
    /// # Panics
    ///
    /// When `instances` does not hold a whole number of instance records.
    #[must_use]
    pub fn instances(instances: BufferSlice) -> Self {
        assert!(
            instances
                .size
                .is_multiple_of(mem::size_of::<AccelerationStructureInstance>() as u32),
            "acceleration structure instances require a size that is a multiple of an instance record"
        );
        Self {
            geometry: Geometry::Instances { instances },
            name: None,
        }
    }

    /// Names the Acceleration Structure, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }
}

pub(crate) struct AccelerationStructure {
    pub(crate) structure: vk::AccelerationStructureKHR,
    pub(crate) address: DeviceAddress,
    pub(crate) storage: BufferHandle,
    pub(crate) scratch_size: u64,
    pub(crate) geometry: Geometry,
}

impl AccelerationStructure {
    pub(crate) fn dispose(self, deferred: &mut DeferredDestruction) {
        deferred.add_acceleration_structure(self.structure);
    }
}

impl GraphicsDevice {
    /// Creates an Acceleration Structure from its declaration.
    ///
    /// The Gpu allocates the memory the structure is held in; the scratch memory a build reads is
    /// the caller's, sized by [`acceleration_structure_scratch_size`] and passed to
    /// [`build`](crate::vulkan::CommandBuffer::build_acceleration_structure).
    ///
    /// # Errors
    ///
    /// The errors of [`GraphicsDevice::create_buffer`] for the memory the structure needs, any
    /// Vulkan error raised while creating the structure, and
    /// [`BackendError::InvalidBufferHandle`] when a buffer the geometry names is not live.
    ///
    /// # Panics
    ///
    /// When the geometry holds no primitive, when a buffer the geometry names has no Device
    /// Address, and when the structure does not fit in a Gpu Buffer the backend can create.
    pub fn create_acceleration_structure(
        &self,
        decl: AccelerationStructureDecl,
    ) -> Result<AccelerationStructureHandle, BackendError> {
        assert!(
            decl.geometry.primitive_count() > 0,
            "acceleration structure requires at least one primitive"
        );
        let sizes = self.build_sizes(decl.geometry)?;
        let storage = self.create_buffer(
            BufferDecl::device(u32::try_from(sizes.acceleration_structure_size).expect(
                "acceleration structure storage exceeds the largest Gpu Buffer the backend creates",
            ))
            .acceleration_structure(),
        )?;
        let storage_buffer = self
            .buffers
            .read()
            .get(storage)
            .copied()
            .expect("acceleration structure storage buffer was just created");
        let create_info = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(storage_buffer)
            .size(sizes.acceleration_structure_size)
            .ty(decl.geometry.ty());
        let structure = match unsafe {
            self.acceleration_structure
                .create_acceleration_structure(&create_info, None)
        }
        .vk()
        {
            Ok(structure) => structure,
            Err(error) => {
                self.destroy_buffer(storage);
                return Err(error);
            }
        };
        if let Some(name) = decl.name {
            self.set_name(structure, name);
        }
        let address = DeviceAddress::new(unsafe {
            self.acceleration_structure
                .get_acceleration_structure_device_address(
                    &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                        .acceleration_structure(structure),
                )
        });
        Ok(self
            .acceleration_structures
            .write()
            .insert(AccelerationStructure {
                structure,
                address,
                storage,
                scratch_size: sizes.build_scratch_size,
                geometry: decl.geometry,
            }))
    }

    /// The scratch memory a build of `decl` reads, in bytes.
    ///
    /// The scratch is a Gpu Buffer the caller owns: create one of this size with
    /// [`BufferDecl::storage`] and [`BufferDecl::address`], and reuse it for every build whose
    /// scratch fits. A build needs its own scratch, so two builds sharing one must not overlap.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when a buffer the geometry names is not live.
    ///
    /// # Panics
    ///
    /// When a buffer the geometry names has no Device Address.
    pub fn acceleration_structure_scratch_size(
        &self,
        decl: &AccelerationStructureDecl,
    ) -> Result<u32, BackendError> {
        let sizes = self.build_sizes(decl.geometry)?;
        Ok(u32::try_from(sizes.build_scratch_size).expect(
            "acceleration structure scratch exceeds the largest Gpu Buffer the backend creates",
        ))
    }

    fn build_sizes(
        &self,
        geometry: Geometry,
    ) -> Result<vk::AccelerationStructureBuildSizesInfoKHR<'static>, BackendError> {
        let primitive_count = geometry.primitive_count();
        let ty = geometry.ty();
        let geometry = geometry_info(geometry, &self.buffer_data.read())?;
        let build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(ty)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .geometries(slice::from_ref(&geometry));
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        unsafe {
            self.acceleration_structure
                .get_acceleration_structure_build_sizes(
                    vk::AccelerationStructureBuildTypeKHR::DEVICE,
                    &build_info,
                    &[primitive_count],
                    &mut sizes,
                )
        };
        Ok(sizes)
    }

    /// Destroys an Acceleration Structure through Deferred Destruction.
    ///
    /// The structure and the memory it is held in are freed once the Gpu has finished the work that
    /// could use them. An invalid handle is ignored.
    pub fn destroy_acceleration_structure(&self, handle: AccelerationStructureHandle) {
        self.acceleration_structures_to_destroy
            .lock()
            .insert(handle);
    }

    /// The buffer the Acceleration Structure is held in, for the barriers a build and a trace need.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidAccelerationStructureHandle`] when `handle` names no live structure.
    pub fn acceleration_structure_storage(
        &self,
        handle: AccelerationStructureHandle,
    ) -> Result<BufferSlice, BackendError> {
        let acceleration_structures = self.acceleration_structures.read();
        let structure = acceleration_structures
            .get(handle)
            .ok_or(BackendError::InvalidAccelerationStructureHandle(handle))?;
        let buffer_data = self.buffer_data.read();
        Ok(BufferSlice {
            buffer: structure.storage,
            offset: 0,
            size: buffer_data
                .get(structure.storage)
                .ok_or(BackendError::InvalidAccelerationStructureHandle(handle))?
                .size,
        })
    }

    /// The Device Address of an Acceleration Structure, which instances name it by.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidAccelerationStructureHandle`] when `handle` names no live structure.
    pub fn acceleration_structure_address(
        &self,
        handle: AccelerationStructureHandle,
    ) -> Result<DeviceAddress, BackendError> {
        self.acceleration_structures
            .read()
            .get(handle)
            .map(|structure| structure.address)
            .ok_or(BackendError::InvalidAccelerationStructureHandle(handle))
    }
}

#[test]
fn instance_record_matches_the_gpu_layout() {
    assert_eq!(mem::size_of::<AccelerationStructureInstance>(), 64);
}

#[test]
fn instance_fields_pack_into_their_bits() {
    let address = DeviceAddress::new(0x1234);
    let instance = AccelerationStructureInstance::new(Matrix4::identity(), address)
        .custom_index(0x00ff_ffff)
        .mask(0xab)
        .shader_binding_table_record(5)
        .force_opaque(true);
    assert_eq!(instance.acceleration_structure, 0x1234);
    assert_eq!(instance.instance_custom_index_and_mask, 0xabff_ffff);
    assert_eq!(
        instance.shader_binding_table_record_offset_and_flags,
        vk::GeometryInstanceFlagsKHR::FORCE_OPAQUE.as_raw() << 24 | 5
    );
}
