// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem;

use arrayvec::ArrayVec;
use ash::vk;
use containers::{SparsePool, decl_handle};
use nalgebra::Matrix4;

use crate::{
    BackendError,
    vulkan::{
        BufferDataPool, BufferDecl, BufferHandle, BufferSlice, DeferredDestruction, DeviceAddress,
        GraphicsDevice, wrapper::QueryPoolWrapper,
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

decl_handle!(
    /// Names a compaction query living on the Gpu.
    ///
    /// The query holds the compacted size of each Acceleration Structure the caller copies. Create
    /// it with [`GraphicsDevice::create_compaction_query`], record
    /// [`CommandBuffer::write_compaction_sizes`] for it, wait for that submission, and read
    /// [`GraphicsDevice::compaction_sizes`].
    pub struct CompactionQueryHandle
);

pub(crate) type CompactionQueryPool = SparsePool<CompactionQueryHandle, CompactionQuery>;

pub(crate) struct CompactionQuery {
    pub(crate) pool: vk::QueryPool,
    pub(crate) count: u32,
}

/// How many geometries one Acceleration Structure takes.
pub(crate) const MAX_GEOMETRIES: usize = 16;

/// One instance of an Acceleration Structure inside a top-level Acceleration Structure.
///
/// A Host Buffer of instances is written by mapping it as this type: the layout is the one the Gpu
/// reads instance records in, so a slice of them is what
/// [`AccelerationStructureDecl::instances`] takes.
///
/// # Examples
///
/// ```no_run
/// use backend::{AccelerationStructureInstance, DeviceAddress};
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
const INSTANCE_ALIGNMENT: u32 = 16;
const AABB_SIZE: u32 = 24;
const AABB_ALIGNMENT: u32 = 8;

/// What a Build may spend to make an Acceleration Structure faster to walk.
///
/// The constructors [`fast_trace`](BuildFlags::fast_trace), [`fast_build`](BuildFlags::fast_build),
/// and [`low_memory`](BuildFlags::low_memory) pick what the Build spends, and
/// [`allow_update`](BuildFlags::allow_update) and
/// [`allow_compaction`](BuildFlags::allow_compaction) add what a later Build or copy relies on. A
/// declaration that names no flags builds with [`fast_trace`](BuildFlags::fast_trace).
///
/// The flags are part of the structure for its whole life, because they change its size and the
/// shape of the tree the Gpu builds.
///
/// # Examples
///
/// ```no_run
/// use backend::BuildFlags;
///
/// let static_mesh = BuildFlags::fast_trace();
/// let skinned_mesh = BuildFlags::fast_build().allow_update();
/// let huge_mesh = BuildFlags::low_memory();
/// # let _ = (static_mesh, skinned_mesh, huge_mesh);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildFlags(vk::BuildAccelerationStructureFlagsKHR);

impl BuildFlags {
    /// Spends Build time to make a Trace walk the structure faster, for geometry that stands still.
    #[must_use]
    pub fn fast_trace() -> Self {
        Self(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
    }

    /// Spends Trace time to make a Build faster, for geometry that moves every frame.
    #[must_use]
    pub fn fast_build() -> Self {
        Self(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_BUILD)
    }

    /// Trades speed for memory, for a structure that has to fit.
    #[must_use]
    pub fn low_memory() -> Self {
        Self(vk::BuildAccelerationStructureFlagsKHR::LOW_MEMORY)
    }

    /// Lets a later Build update the structure in place instead of rebuilding it.
    #[must_use]
    pub fn allow_update(mut self) -> Self {
        self.0 |= vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE;
        self
    }

    /// Lets a later copy compact the structure into less memory.
    #[must_use]
    pub fn allow_compaction(mut self) -> Self {
        self.0 |= vk::BuildAccelerationStructureFlagsKHR::ALLOW_COMPACTION;
        self
    }

    pub(crate) fn allows_update(self) -> bool {
        self.0
            .contains(vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE)
    }

    pub(crate) fn to_vk(self) -> vk::BuildAccelerationStructureFlagsKHR {
        self.0
    }
}

/// The texel layout of the positions an Acceleration Structure reads.
///
/// These are the layouts the Gpu accepts for triangle geometry; a vertex is always the first
/// attribute of the vertex it is read from, so the stride can pack it among others.
///
/// # Examples
///
/// ```no_run
/// use backend::VertexFormat;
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

    /// The alignment the Gpu requires of the address of the first position, in bytes.
    ///
    /// It is the component size of the format, which is smaller than the size of one position for
    /// every format wider than one component.
    #[must_use]
    pub fn alignment(self) -> u32 {
        match self {
            Self::Float32x3 | Self::Float32x2 => 4,
            Self::Float16x3 | Self::Float16x2 | Self::Snorm16x4 | Self::Snorm16x2 => 2,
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
    /// Pass an affine matrix only. A last row other than `[0, 0, 0, 1]` places the instance
    /// wrongly, and the Gpu reports nothing.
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
    pub fn no_cull(self, disabled: bool) -> Self {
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

    /// Makes every hit on this instance transparent, so an any-hit shader runs for it.
    ///
    /// This overrides [`GeometryFlags::opaque`] on the geometries the instance places.
    #[must_use]
    pub fn force_transparent(self, transparent: bool) -> Self {
        self.flag(vk::GeometryInstanceFlagsKHR::FORCE_NO_OPAQUE, transparent)
    }

    /// Inverts the facing test the Gpu uses to cull the triangles of this instance.
    #[must_use]
    pub fn flip_facing(self, flipped: bool) -> Self {
        self.flag(vk::GeometryInstanceFlagsKHR::TRIANGLE_FLIP_FACING, flipped)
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

/// What the Gpu may assume about one geometry of an Acceleration Structure.
///
/// Each assumption lets the Gpu skip work during a trace, so state the ones the geometry meets.
/// [`default`](GeometryFlags::default) claims nothing and is always correct.
///
/// # Examples
///
/// ```no_run
/// use backend::GeometryFlags;
///
/// let stone = GeometryFlags::opaque();
/// let leaves = GeometryFlags::default().no_duplicate_any_hit();
/// # let _ = (stone, leaves);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GeometryFlags(vk::GeometryFlagsKHR);

impl GeometryFlags {
    /// States that the geometry is opaque, so the Gpu runs no any-hit shader for it.
    #[must_use]
    pub fn opaque() -> Self {
        Self(vk::GeometryFlagsKHR::OPAQUE)
    }

    /// States that the Gpu runs an any-hit shader at most once for each primitive.
    ///
    /// Without it the Gpu may report the same primitive more than once.
    #[must_use]
    pub fn no_duplicate_any_hit(mut self) -> Self {
        self.0 |= vk::GeometryFlagsKHR::NO_DUPLICATE_ANY_HIT_INVOCATION;
        self
    }

    fn to_vk(self) -> vk::GeometryFlagsKHR {
        self.0
    }
}

/// One triangle range a bottom-level Acceleration Structure reads.
///
/// Triangles are always indexed: every three `u32` indices of `indices` are one triangle, so the
/// size of `indices` decides how many primitives the range holds. A structure of more than one range
/// is what a mesh of more than one material is: the hit shader tells the ranges apart by
/// `GeometryIndex`.
///
/// # Examples
///
/// ```no_run
/// use backend::{BufferSlice, GeometryFlags, TrianglesGeometry};
///
/// # let vertices: BufferSlice = unimplemented!();
/// # let indices: BufferSlice = unimplemented!();
/// let range = TrianglesGeometry::new(vertices, 3000, indices)
///     .stride(32)
///     .flags(GeometryFlags::opaque());
/// # let _ = range;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrianglesGeometry {
    vertices: BufferSlice,
    vertex_format: VertexFormat,
    vertex_stride: u32,
    vertex_count: u32,
    indices: BufferSlice,
    flags: GeometryFlags,
}

impl TrianglesGeometry {
    /// Reads `vertex_count` vertices from `vertices` and the triangles of `indices`.
    ///
    /// Positions are [`Float32x3`](VertexFormat::Float32x3); change the layout with
    /// [`vertex_format`](TrianglesGeometry::vertex_format). The address of `vertices` is aligned
    /// to the component size of the format, and the address of `indices` is aligned to four bytes.
    ///
    /// # Panics
    ///
    /// When `vertex_count` is zero, and when `indices` does not hold a whole number of triangles.
    #[must_use]
    pub fn new(vertices: BufferSlice, vertex_count: u32, indices: BufferSlice) -> Self {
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
            vertices,
            vertex_format,
            vertex_stride: vertex_format.size(),
            vertex_count,
            indices,
            flags: GeometryFlags::default(),
        }
    }

    /// Reads positions in `format`, and sets the stride between vertices to its size.
    #[must_use]
    pub fn vertex_format(mut self, format: VertexFormat) -> Self {
        self.vertex_format = format;
        self.vertex_stride = format.size();
        self
    }

    /// Sets the byte stride between vertices, for positions packed among other attributes.
    ///
    /// # Panics
    ///
    /// When `stride` is smaller than one position.
    #[must_use]
    pub fn stride(mut self, stride: u32) -> Self {
        assert!(
            stride >= self.vertex_format.size(),
            "acceleration structure vertex stride must hold a whole position"
        );
        self.vertex_stride = stride;
        self
    }

    /// States what the Gpu may assume about this range.
    #[must_use]
    pub fn flags(mut self, flags: GeometryFlags) -> Self {
        self.flags = flags;
        self
    }

    fn primitive_count(&self) -> u32 {
        self.indices.size / mem::size_of::<u32>() as u32 / 3
    }

    fn to_info(
        self,
        buffers: &BufferDataPool,
    ) -> Result<vk::AccelerationStructureGeometryKHR<'static>, BackendError> {
        let vertex_data = vk::DeviceOrHostAddressConstKHR {
            device_address: aligned_address(
                buffers,
                self.vertices,
                self.vertex_format.alignment(),
                "vertex data",
            )?,
        };
        let index_data = vk::DeviceOrHostAddressConstKHR {
            device_address: aligned_address(
                buffers,
                self.indices,
                mem::size_of::<u32>() as u32,
                "index data",
            )?,
        };
        Ok(vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(self.flags.to_vk())
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                triangles: vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                    .vertex_format(self.vertex_format.to_vk())
                    .vertex_data(vertex_data)
                    .vertex_stride(self.vertex_stride as _)
                    .max_vertex(self.vertex_count - 1)
                    .index_type(vk::IndexType::UINT32)
                    .index_data(index_data),
            }))
    }
}

/// The geometry an Acceleration Structure reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Geometry<'a> {
    Triangles(&'a [TrianglesGeometry]),
    Aabbs(&'a [AabbsGeometry]),
    Instances { instances: BufferSlice },
}

/// One axis-aligned box range a bottom-level Acceleration Structure reads.
///
/// A box is six `f32` values: the minimum corner, then the maximum corner. A structure of more than
/// one range is what a set of procedural objects is: the hit shader tells the ranges apart by
/// `GeometryIndex`.
///
/// # Examples
///
/// ```no_run
/// use backend::{AabbsGeometry, BufferSlice};
///
/// # let boxes: BufferSlice = unimplemented!();
/// let range = AabbsGeometry::new(boxes, 64);
/// # let _ = range;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AabbsGeometry {
    aabbs: BufferSlice,
    stride: u32,
    count: u32,
    flags: GeometryFlags,
}

impl AabbsGeometry {
    /// Reads `count` boxes from `aabbs`, packed one after another at 24 bytes each.
    ///
    /// The address of `aabbs` is aligned to eight bytes.
    ///
    /// # Panics
    ///
    /// When `count` is zero.
    #[must_use]
    pub fn new(aabbs: BufferSlice, count: u32) -> Self {
        assert!(
            count > 0,
            "acceleration structure aabbs require at least one box"
        );
        Self {
            aabbs,
            stride: AABB_SIZE,
            count,
            flags: GeometryFlags::default(),
        }
    }

    /// Sets the byte stride between boxes, for boxes packed among other data.
    ///
    /// # Panics
    ///
    /// When `stride` is smaller than one box or is not a multiple of eight.
    #[must_use]
    pub fn stride(mut self, stride: u32) -> Self {
        assert!(
            stride >= AABB_SIZE,
            "acceleration structure aabb stride must hold a whole box"
        );
        assert!(
            stride.is_multiple_of(8),
            "acceleration structure aabb stride must be a multiple of eight bytes"
        );
        self.stride = stride;
        self
    }

    /// States what the Gpu may assume about this range.
    #[must_use]
    pub fn flags(mut self, flags: GeometryFlags) -> Self {
        self.flags = flags;
        self
    }

    fn primitive_count(&self) -> u32 {
        self.count
    }

    fn to_info(
        self,
        buffers: &BufferDataPool,
    ) -> Result<vk::AccelerationStructureGeometryKHR<'static>, BackendError> {
        let data = vk::DeviceOrHostAddressConstKHR {
            device_address: aligned_address(buffers, self.aabbs, AABB_ALIGNMENT, "aabb data")?,
        };
        Ok(vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::AABBS)
            .flags(self.flags.to_vk())
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                aabbs: vk::AccelerationStructureGeometryAabbsDataKHR::default()
                    .data(data)
                    .stride(self.stride as _),
            }))
    }
}

impl Geometry<'_> {
    pub(crate) fn ty(&self) -> vk::AccelerationStructureTypeKHR {
        match self {
            Self::Triangles(_) | Self::Aabbs(_) => vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL,
            Self::Instances { .. } => vk::AccelerationStructureTypeKHR::TOP_LEVEL,
        }
    }

    pub(crate) fn primitive_counts<const N: usize>(&self, out: &mut ArrayVec<u32, N>) {
        let start = out.len();
        match self {
            Self::Triangles(geometries) => {
                for geometry in geometries.iter() {
                    push_geometry(out, start, geometry.primitive_count());
                }
            }
            Self::Aabbs(geometries) => {
                for geometry in geometries.iter() {
                    push_geometry(out, start, geometry.primitive_count());
                }
            }
            Self::Instances { instances } => push_geometry(out, start, instance_count(*instances)),
        }
    }

    pub(crate) fn ranges<const N: usize>(
        &self,
        out: &mut ArrayVec<vk::AccelerationStructureBuildRangeInfoKHR, N>,
    ) {
        let start = out.len();
        match self {
            Self::Triangles(geometries) => {
                for geometry in geometries.iter() {
                    push_geometry(out, start, range(geometry.primitive_count()));
                }
            }
            Self::Aabbs(geometries) => {
                for geometry in geometries.iter() {
                    push_geometry(out, start, range(geometry.primitive_count()));
                }
            }
            Self::Instances { instances } => {
                push_geometry(out, start, range(instance_count(*instances)));
            }
        }
    }

    pub(crate) fn infos<const N: usize>(
        &self,
        buffers: &BufferDataPool,
        out: &mut ArrayVec<vk::AccelerationStructureGeometryKHR<'static>, N>,
    ) -> Result<(), BackendError> {
        let start = out.len();
        match self {
            Self::Triangles(geometries) => {
                for geometry in geometries.iter().copied() {
                    push_geometry(out, start, geometry.to_info(buffers)?);
                }
            }
            Self::Aabbs(geometries) => {
                for geometry in geometries.iter().copied() {
                    push_geometry(out, start, geometry.to_info(buffers)?);
                }
            }
            Self::Instances { instances } => {
                let device_address =
                    aligned_address(buffers, *instances, INSTANCE_ALIGNMENT, "instance data")?;
                push_geometry(
                    out,
                    start,
                    vk::AccelerationStructureGeometryKHR::default()
                        .geometry_type(vk::GeometryTypeKHR::INSTANCES)
                        .geometry(vk::AccelerationStructureGeometryDataKHR {
                            instances: vk::AccelerationStructureGeometryInstancesDataKHR::default()
                                .data(vk::DeviceOrHostAddressConstKHR { device_address }),
                        }),
                );
            }
        }
        Ok(())
    }
}

fn range(primitive_count: u32) -> vk::AccelerationStructureBuildRangeInfoKHR {
    vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(primitive_count)
}

fn push_geometry<T, const N: usize>(out: &mut ArrayVec<T, N>, start: usize, value: T) {
    assert!(
        out.len() - start < MAX_GEOMETRIES,
        "an Acceleration Structure takes at most {MAX_GEOMETRIES} geometries"
    );
    assert!(
        out.try_push(value).is_ok(),
        "a batch of Acceleration Structure builds holds at most {N} geometries"
    );
}

fn instance_count(instances: BufferSlice) -> u32 {
    instances.size / mem::size_of::<AccelerationStructureInstance>() as u32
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

pub(crate) fn aligned_address(
    buffers: &BufferDataPool,
    slice: BufferSlice,
    alignment: u32,
    what: &str,
) -> Result<u64, BackendError> {
    let address = slice_address(buffers, slice)?;
    assert!(
        address.is_multiple_of(u64::from(alignment)),
        "acceleration structure {what} requires an address aligned to {alignment} bytes"
    );
    Ok(address)
}

/// What an Acceleration Structure is built from.
///
/// Start from [`triangles`](AccelerationStructureDecl::triangles) for a bottom-level structure or
/// [`instances`](AccelerationStructureDecl::instances) for a top-level one. The declaration is
/// passed again to every [`build`](crate::CommandBuffer::build_acceleration_structures), so
/// a buffer whose contents change between builds updates the structure without a new declaration.
///
/// The [build flags](AccelerationStructureDecl::build_flags) change the size the structure and its
/// scratch take, so a build must name the same declaration the structure was created from.
///
/// # Examples
///
/// ```no_run
/// use backend::{AccelerationStructureDecl, BuildFlags, BufferSlice, TrianglesGeometry};
///
/// # let vertices: BufferSlice = unimplemented!();
/// # let indices: BufferSlice = unimplemented!();
/// # let instances: BufferSlice = unimplemented!();
/// let stone = TrianglesGeometry::new(vertices, 1000, indices);
/// let wood = TrianglesGeometry::new(vertices, 500, indices);
/// let mesh = AccelerationStructureDecl::triangles(&[stone, wood]);
/// let scene =
///     AccelerationStructureDecl::instances(instances).build_flags(BuildFlags::fast_build());
/// # let _ = (mesh, scene);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccelerationStructureDecl<'a> {
    geometry: Geometry<'a>,
    build_flags: BuildFlags,
    name: Option<&'a str>,
}

impl<'a> AccelerationStructureDecl<'a> {
    /// Declares a bottom-level Acceleration Structure of the triangle ranges in `geometry`.
    ///
    /// Each range keeps its own vertex buffer, index buffer, vertex layout, and flags, so a mesh of
    /// more than one material stays one structure and the hit shader tells the ranges apart by
    /// `GeometryIndex`.
    ///
    /// # Panics
    ///
    /// When `geometry` holds no range.
    #[must_use]
    pub fn triangles(geometry: &'a [TrianglesGeometry]) -> Self {
        assert!(
            !geometry.is_empty(),
            "acceleration structure requires at least one geometry"
        );
        Self {
            geometry: Geometry::Triangles(geometry),
            build_flags: BuildFlags::fast_trace(),
            name: None,
        }
    }

    /// Declares a top-level Acceleration Structure of instances read from `instances`.
    ///
    /// The slice holds whole [`AccelerationStructureInstance`] records, so its size decides how many
    /// instances the structure holds. Its address is aligned to sixteen bytes.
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
            build_flags: BuildFlags::fast_trace(),
            name: None,
        }
    }

    /// Sets what a Build may spend to make the structure faster to walk.
    #[must_use]
    pub fn build_flags(mut self, flags: BuildFlags) -> Self {
        self.build_flags = flags;
        self
    }

    /// Declares a bottom-level Acceleration Structure of the box ranges in `geometry`.
    ///
    /// Each range keeps its own buffer, stride, and flags, so a set of procedural objects stays one
    /// structure and the hit shader tells the ranges apart by `GeometryIndex`. A group with an
    /// intersection shader runs for these boxes.
    ///
    /// # Panics
    ///
    /// When `geometry` holds no range.
    #[must_use]
    pub fn aabbs(geometry: &'a [AabbsGeometry]) -> Self {
        assert!(
            !geometry.is_empty(),
            "acceleration structure requires at least one geometry"
        );
        Self {
            geometry: Geometry::Aabbs(geometry),
            build_flags: BuildFlags::fast_trace(),
            name: None,
        }
    }

    /// Names the Acceleration Structure, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub(crate) fn geometry(&self) -> &Geometry<'a> {
        &self.geometry
    }

    /// The type of the Acceleration Structure the declaration builds.
    ///
    /// The type is the `ty` of [`vk::AccelerationStructureBuildGeometryInfoKHR`], which
    /// `vkCmdBuildAccelerationStructuresKHR` reads. A bottom-level structure holds the Geometry of
    /// a mesh; a top-level structure holds the Instances of other structures.
    #[must_use]
    pub fn ty(&self) -> vk::AccelerationStructureTypeKHR {
        self.geometry.ty()
    }

    /// The Build Flags of the declaration.
    ///
    /// The flags are the `flags` of [`vk::AccelerationStructureBuildGeometryInfoKHR`], which
    /// `vkCmdBuildAccelerationStructuresKHR` reads. A Build has to name the flags the structure
    /// was created from, because they change its size and the tree the Gpu builds.
    #[must_use]
    pub fn flags(&self) -> BuildFlags {
        self.build_flags
    }

    pub(crate) fn shape(&self) -> StructureShape {
        let mut primitive_counts = ArrayVec::new();
        self.geometry.primitive_counts(&mut primitive_counts);
        StructureShape {
            ty: self.geometry.ty(),
            flags: self.build_flags.to_vk(),
            primitive_counts,
        }
    }
}

/// One build of an Acceleration Structure, as a batch of builds records it.
///
/// The build reads the geometry `decl` names and writes the structure. A batch runs its builds in
/// any order, so a top-level structure cannot read a bottom-level structure that the same batch
/// builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccelerationStructureBuild<'a> {
    /// The Acceleration Structure the build writes.
    pub structure: AccelerationStructureHandle,
    /// The working memory the build uses.
    pub scratch: BufferSlice,
    /// What the structure is built from.
    pub decl: AccelerationStructureDecl<'a>,
    /// What the build does to the structure.
    pub mode: BuildMode,
}

impl<'a> AccelerationStructureBuild<'a> {
    /// A build of `structure` from `decl` that uses `scratch`.
    #[must_use]
    pub fn new(
        structure: AccelerationStructureHandle,
        scratch: BufferSlice,
        decl: AccelerationStructureDecl<'a>,
    ) -> Self {
        Self {
            structure,
            scratch,
            decl,
            mode: BuildMode::Build,
        }
    }

    /// An update of `structure` from `decl` that uses `scratch`, which refits the structure in
    /// place to geometry of the same shape.
    ///
    /// # Panics
    ///
    /// When `decl` does not allow updates.
    #[must_use]
    pub fn update(
        structure: AccelerationStructureHandle,
        scratch: BufferSlice,
        decl: AccelerationStructureDecl<'a>,
    ) -> Self {
        assert!(
            decl.flags().allows_update(),
            "an update requires a declaration built with BuildFlags::allow_update"
        );
        Self {
            structure,
            scratch,
            decl,
            mode: BuildMode::Update,
        }
    }
}

/// What a Build does to the Acceleration Structure it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildMode {
    /// Builds the structure from its geometry.
    Build,
    /// Refits the structure in place to geometry of the same shape.
    Update,
}

impl BuildMode {
    pub(crate) fn to_vk(self) -> vk::BuildAccelerationStructureModeKHR {
        match self {
            Self::Build => vk::BuildAccelerationStructureModeKHR::BUILD,
            Self::Update => vk::BuildAccelerationStructureModeKHR::UPDATE,
        }
    }
}

pub(crate) struct AccelerationStructure {
    pub(crate) structure: vk::AccelerationStructureKHR,
    pub(crate) address: DeviceAddress,
    pub(crate) storage: BufferHandle,
    pub(crate) shape: StructureShape,
}

/// The geometry and flags a structure was created from, which every Build of it has to repeat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StructureShape {
    ty: vk::AccelerationStructureTypeKHR,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    primitive_counts: ArrayVec<u32, MAX_GEOMETRIES>,
}

impl StructureShape {
    /// What differs between this shape and the shape a Build names, or `None` when they match.
    pub(crate) fn difference(&self, asked: &Self) -> Option<&'static str> {
        if self.flags != asked.flags {
            Some("the Build Flags")
        } else if self.ty != asked.ty {
            Some("the structure type")
        } else if self.primitive_counts.as_slice() != asked.primitive_counts.as_slice() {
            Some("the primitive counts")
        } else {
            None
        }
    }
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
    /// the caller's, sized by
    /// [`acceleration_structure_scratch_size`](GraphicsDevice::acceleration_structure_scratch_size)
    /// and passed to
    /// [`build`](crate::CommandBuffer::build_acceleration_structures).
    ///
    /// # Errors
    ///
    /// The errors of [`GraphicsDevice::create_buffer`] for the memory the structure needs, any
    /// Vulkan error raised while creating the structure, and
    /// [`BackendError::InvalidBufferHandle`] when a buffer the geometry names is not live.
    ///
    /// # Panics
    ///
    /// When the declaration holds more geometry or primitives than the
    /// [`GraphicsLimits`](crate::GraphicsLimits) allow, when a buffer the geometry
    /// names has no Device Address, when a buffer the geometry names has an address the Gpu does not
    /// accept for its data, and when the structure does not fit in a Gpu Buffer the backend can
    /// create.
    pub fn create_acceleration_structure(
        &self,
        decl: AccelerationStructureDecl,
    ) -> Result<AccelerationStructureHandle, BackendError> {
        self.validate_geometry(&decl.geometry);
        let sizes = self.build_sizes(
            &decl.geometry,
            decl.build_flags,
            &self.pools.read().buffer_data,
        )?;
        self.create_acceleration_structure_sized(
            decl.shape(),
            sizes.acceleration_structure_size,
            decl.name,
        )
    }

    /// Creates a query that holds the compacted size of each Acceleration Structure a compaction
    /// copies.
    ///
    /// Create it, record [`CommandBuffer::write_compaction_sizes`] for it, wait for that submission,
    /// then read [`compaction_sizes`](GraphicsDevice::compaction_sizes). The sizes size the
    /// structures
    /// [`create_compacted_acceleration_structure`](GraphicsDevice::create_compacted_acceleration_structure)
    /// makes.
    ///
    /// # Errors
    ///
    /// Returns the Vulkan errors raised while the query is created.
    ///
    /// # Panics
    ///
    /// When `count` is zero.
    pub fn create_compaction_query(
        &self,
        count: u32,
    ) -> Result<CompactionQueryHandle, BackendError> {
        assert!(count > 0, "a compaction query holds at least one result");
        let query = QueryPoolWrapper::new(
            self.raw(),
            &vk::QueryPoolCreateInfo::default()
                .query_type(vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR)
                .query_count(count),
        )?;
        Ok(self.compaction_queries.write().insert(CompactionQuery {
            pool: query.take(),
            count,
        }))
    }

    /// Queues a compaction query for Deferred Destruction.
    ///
    /// An invalid handle is ignored.
    pub fn destroy_compaction_query(&self, handle: CompactionQueryHandle) {
        self.compaction_queries_to_destroy.lock().insert(handle);
    }

    /// The compacted size of each Acceleration Structure the recorded query named, in order.
    ///
    /// The sizes are valid once the submission that recorded
    /// [`CommandBuffer::write_compaction_sizes`] finished.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidCompactionQueryHandle`] when `handle` names no live query, and the
    /// Vulkan errors raised while the results are read.
    pub fn compaction_sizes(
        &self,
        handle: CompactionQueryHandle,
    ) -> Result<Vec<u64>, BackendError> {
        let queries = self.compaction_queries.read();
        let query = queries
            .get(handle)
            .ok_or(BackendError::InvalidCompactionQueryHandle(handle))?;
        let mut sizes = vec![0u64; query.count as usize];
        // SAFETY: `query.pool` is a compaction query pool this device created with `count`
        // results, and `sizes` holds exactly that many entries. `TYPE_64` makes the driver write
        // one `u64` per result, which is the element type of `sizes`.
        unsafe {
            self.raw().get_query_pool_results(
                query.pool,
                0,
                &mut sizes,
                vk::QueryResultFlags::TYPE_64,
            )
        }?;
        Ok(sizes)
    }

    /// Creates the Acceleration Structure a compaction copies `source` into.
    ///
    /// The structure has the type of `source`, holds `size` bytes, and has no name.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidAccelerationStructureHandle`] when `source` is not live, and the
    /// errors of [`GraphicsDevice::create_buffer`] for the memory the structure needs.
    ///
    /// # Panics
    ///
    /// When `size` does not fit in a Gpu Buffer the backend can create.
    pub fn create_compacted_acceleration_structure(
        &self,
        source: AccelerationStructureHandle,
        size: u64,
    ) -> Result<AccelerationStructureHandle, BackendError> {
        let shape = self
            .pools
            .read()
            .acceleration_structures
            .get(source)
            .ok_or(BackendError::InvalidAccelerationStructureHandle(source))?
            .shape
            .clone();
        self.create_acceleration_structure_sized(shape, size, None)
    }

    fn create_acceleration_structure_sized(
        &self,
        shape: StructureShape,
        size: vk::DeviceSize,
        name: Option<&str>,
    ) -> Result<AccelerationStructureHandle, BackendError> {
        let ty = shape.ty;
        let storage = self.create_buffer(
            BufferDecl::device(u32::try_from(size).expect(
                "acceleration structure storage exceeds the largest Gpu Buffer the backend creates",
            ))
            .acceleration_structure(),
        )?;
        let storage_buffer = self
            .pools
            .read()
            .buffers
            .get(storage)
            .copied()
            .expect("acceleration structure storage buffer was just created");
        let create_info = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(storage_buffer)
            .size(size)
            .ty(ty);
        // SAFETY: `acceleration_structure` is the acceleration structure loader of this device,
        // `storage_buffer` is a buffer this device just created with
        // `BufferDecl::acceleration_structure` and `size` bytes, and the create info asks for a
        // structure of exactly that size in it. `None` matches the default allocation callbacks.
        let created = unsafe {
            self.acceleration_structure
                .create_acceleration_structure(&create_info, None)
        };
        let structure = match created {
            Ok(structure) => structure,
            Err(error) => {
                self.destroy_buffer(storage);
                return Err(error.into());
            }
        };
        if let Some(name) = name {
            self.set_name(structure, name);
        }
        // SAFETY: `structure` was created on this device just above and has not been destroyed,
        // so the handle is live.
        let address = DeviceAddress::new(unsafe {
            self.acceleration_structure
                .get_acceleration_structure_device_address(
                    &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                        .acceleration_structure(structure),
                )
        });
        Ok(self
            .pools
            .write()
            .acceleration_structures
            .insert(AccelerationStructure {
                structure,
                address,
                storage,
                shape,
            }))
    }

    /// The scratch memory a build of `decl` reads, in bytes.
    ///
    /// The scratch is a Gpu Buffer the caller owns: create one of this size with
    /// [`BufferDecl::storage`](crate::BufferDecl::storage) and
    /// [`BufferDecl::address`](crate::BufferDecl::address), and reuse it for every build
    /// whose scratch fits. A build needs its own scratch, so two builds sharing one must not
    /// overlap.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when a buffer the geometry names is not live.
    ///
    /// # Panics
    ///
    /// When a buffer the geometry names has no Device Address or an address the Gpu does not accept
    /// for its data, and when the declaration holds more geometry or primitives than the
    /// [`GraphicsLimits`](crate::GraphicsLimits) allow.
    pub fn acceleration_structure_scratch_size(
        &self,
        decl: &AccelerationStructureDecl,
        mode: BuildMode,
    ) -> Result<u32, BackendError> {
        self.validate_geometry(&decl.geometry);
        let sizes = self.build_sizes(
            &decl.geometry,
            decl.build_flags,
            &self.pools.read().buffer_data,
        )?;
        let size = match mode {
            BuildMode::Build => sizes.build_scratch_size,
            BuildMode::Update => sizes.update_scratch_size,
        };
        Ok(u32::try_from(size).expect(
            "acceleration structure scratch exceeds the largest Gpu Buffer the backend creates",
        ))
    }

    pub(crate) fn validate_geometry(&self, geometry: &Geometry) {
        let limits = self.limits;
        match geometry {
            Geometry::Triangles(geometries) => {
                assert!(
                    geometries.len() as u64 <= limits.max_geometry_count,
                    "the Gpu holds at most {} geometries in one Acceleration Structure",
                    limits.max_geometry_count
                );
                for geometry in geometries.iter() {
                    let primitive_count = geometry.primitive_count();
                    assert!(
                        primitive_count > 0,
                        "acceleration structure requires at least one primitive"
                    );
                    assert!(
                        u64::from(primitive_count) <= limits.max_primitive_count,
                        "the Gpu holds at most {} primitives in one geometry",
                        limits.max_primitive_count
                    );
                }
            }
            Geometry::Aabbs(geometries) => {
                assert!(
                    geometries.len() as u64 <= limits.max_geometry_count,
                    "the Gpu holds at most {} geometries in one Acceleration Structure",
                    limits.max_geometry_count
                );
                for geometry in geometries.iter() {
                    assert!(
                        u64::from(geometry.primitive_count()) <= limits.max_primitive_count,
                        "the Gpu holds at most {} primitives in one geometry",
                        limits.max_primitive_count
                    );
                }
            }
            Geometry::Instances { instances } => {
                let count = instance_count(*instances);
                assert!(
                    count > 0,
                    "acceleration structure requires at least one primitive"
                );
                assert!(
                    u64::from(count) <= limits.max_instance_count,
                    "the Gpu holds at most {} instances in one Acceleration Structure",
                    limits.max_instance_count
                );
            }
        }
    }

    pub(crate) fn build_sizes(
        &self,
        geometry: &Geometry,
        build_flags: BuildFlags,
        buffers: &BufferDataPool,
    ) -> Result<vk::AccelerationStructureBuildSizesInfoKHR<'static>, BackendError> {
        let mut primitive_counts = ArrayVec::<u32, MAX_GEOMETRIES>::new();
        geometry.primitive_counts(&mut primitive_counts);
        let mut geometries =
            ArrayVec::<vk::AccelerationStructureGeometryKHR<'static>, MAX_GEOMETRIES>::new();
        geometry.infos(buffers, &mut geometries)?;
        let build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(geometry.ty())
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .flags(build_flags.to_vk())
            .geometries(&geometries);
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        // SAFETY: `acceleration_structure` is the loader of this device, and `build_info` borrows
        // `geometries` and `primitive_counts`, which are locals of this function. The addresses in
        // the geometries come from buffers of the `buffers` pool the caller holds a guard over, so
        // they stay valid for the call.
        unsafe {
            self.acceleration_structure
                .get_acceleration_structure_build_sizes(
                    vk::AccelerationStructureBuildTypeKHR::DEVICE,
                    &build_info,
                    &primitive_counts,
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
        let pools = self.pools.read();
        let structure = pools
            .acceleration_structures
            .get(handle)
            .ok_or(BackendError::InvalidAccelerationStructureHandle(handle))?;
        let buffer_data = &pools.buffer_data;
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
        self.pools
            .read()
            .acceleration_structures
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

#[test]
fn instance_flags_pack_above_the_record_offset() {
    let instance = AccelerationStructureInstance::new(Matrix4::identity(), DeviceAddress::new(0))
        .shader_binding_table_record(7)
        .flip_facing(true)
        .force_transparent(true);
    assert_eq!(
        instance.shader_binding_table_record_offset_and_flags,
        (vk::GeometryInstanceFlagsKHR::TRIANGLE_FLIP_FACING
            | vk::GeometryInstanceFlagsKHR::FORCE_NO_OPAQUE)
            .as_raw()
            << 24
            | 7
    );
}

#[test]
fn geometry_flags_reach_the_gpu_as_their_bits() {
    assert_eq!(
        GeometryFlags::default().to_vk(),
        vk::GeometryFlagsKHR::empty()
    );
    assert_eq!(
        GeometryFlags::opaque().to_vk(),
        vk::GeometryFlagsKHR::OPAQUE
    );
    assert_eq!(
        GeometryFlags::default().no_duplicate_any_hit().to_vk(),
        vk::GeometryFlagsKHR::NO_DUPLICATE_ANY_HIT_INVOCATION
    );
    assert_eq!(
        GeometryFlags::opaque().no_duplicate_any_hit().to_vk(),
        vk::GeometryFlagsKHR::OPAQUE | vk::GeometryFlagsKHR::NO_DUPLICATE_ANY_HIT_INVOCATION
    );
}

#[test]
fn build_flags_reach_the_gpu_as_their_bits() {
    assert_eq!(
        BuildFlags::fast_trace().to_vk(),
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE
    );
    assert_eq!(
        BuildFlags::fast_build().to_vk(),
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_BUILD
    );
    assert_eq!(
        BuildFlags::low_memory().to_vk(),
        vk::BuildAccelerationStructureFlagsKHR::LOW_MEMORY
    );
    assert_eq!(
        BuildFlags::fast_build()
            .allow_update()
            .allow_compaction()
            .to_vk(),
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_BUILD
            | vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE
            | vk::BuildAccelerationStructureFlagsKHR::ALLOW_COMPACTION
    );
}

#[test]
fn vertex_alignment_divides_one_position() {
    for format in [
        VertexFormat::Float32x3,
        VertexFormat::Float32x2,
        VertexFormat::Float16x3,
        VertexFormat::Float16x2,
        VertexFormat::Snorm16x4,
        VertexFormat::Snorm16x2,
    ] {
        assert!(format.size().is_multiple_of(format.alignment()));
        assert!(format.alignment().is_power_of_two());
    }
}

#[test]
fn every_geometry_range_contributes_its_own_primitives() {
    let stone = TrianglesGeometry::new(slice(0, 0), 100, slice(0, 300));
    let wood = TrianglesGeometry::new(slice(0, 0), 100, slice(0, 96));
    let geometry = Geometry::Triangles(&[stone, wood]);
    let mut counts = ArrayVec::<u32, MAX_GEOMETRIES>::new();
    geometry.primitive_counts(&mut counts);
    assert_eq!(counts.as_slice(), [25, 8]);
    assert_eq!(
        geometry.ty(),
        vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL
    );
    let mut ranges = ArrayVec::<_, MAX_GEOMETRIES>::new();
    geometry.ranges(&mut ranges);
    assert_eq!(
        ranges
            .iter()
            .map(|range| range.primitive_count)
            .collect::<Vec<_>>(),
        [25, 8]
    );
}

#[test]
fn an_instance_structure_counts_whole_records() {
    let geometry = Geometry::Instances {
        instances: slice(0, 3 * 64),
    };
    let mut counts = ArrayVec::<u32, MAX_GEOMETRIES>::new();
    geometry.primitive_counts(&mut counts);
    assert_eq!(counts.as_slice(), [3]);
    assert_eq!(geometry.ty(), vk::AccelerationStructureTypeKHR::TOP_LEVEL);
}

#[test]
fn an_aabb_range_counts_its_own_boxes() {
    let stone = AabbsGeometry::new(slice(0, 24 * 4), 4);
    let wood = AabbsGeometry::new(slice(0, 32 * 2), 2).stride(32);
    let geometry = Geometry::Aabbs(&[stone, wood]);
    let mut counts = ArrayVec::<u32, MAX_GEOMETRIES>::new();
    geometry.primitive_counts(&mut counts);
    assert_eq!(counts.as_slice(), [4, 2]);
    assert_eq!(
        geometry.ty(),
        vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL
    );
    assert_eq!(stone.stride, 24);
    assert_eq!(wood.stride, 32);
}

#[test]
#[should_panic(expected = "must hold a whole box")]
fn an_aabb_stride_smaller_than_one_box_is_rejected() {
    let _ = AabbsGeometry::new(slice(0, 24), 1).stride(16);
}

#[test]
#[should_panic(expected = "multiple of eight bytes")]
fn an_aabb_stride_must_be_a_multiple_of_eight() {
    let _ = AabbsGeometry::new(slice(0, 24), 1).stride(25);
}

#[test]
#[should_panic(expected = "at least one box")]
fn an_aabb_range_needs_a_box() {
    let _ = AabbsGeometry::new(slice(0, 24), 0);
}

#[test]
#[should_panic(expected = "multiple of three indices")]
fn indices_must_hold_whole_triangles() {
    let _ = TrianglesGeometry::new(slice(0, 0), 100, slice(0, 8));
}

#[test]
#[should_panic(expected = "must hold a whole position")]
fn a_stride_smaller_than_one_position_is_rejected() {
    let _ = TrianglesGeometry::new(slice(0, 0), 100, slice(0, 12)).stride(4);
}

#[cfg(test)]
use self::tests::slice;

/// The test-only helpers of this module.
#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a Buffer Slice of `size` bytes at `offset` over the default Buffer Handle.
    pub(super) fn slice(offset: u32, size: u32) -> BufferSlice {
        BufferSlice {
            buffer: BufferHandle::default(),
            offset,
            size,
        }
    }
}
