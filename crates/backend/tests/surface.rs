use backend::BackendError;
use backend::vk;
use backend::vulkan::{
    Acquired, AcquiredImage, Anisotropy, Api, Attachment, AttachmentLayoutDecl, BufferDecl,
    BufferHandle, BufferSlice, ComputePipelineHandle, ComputeShader, Descriptor, Device,
    DeviceAddress, Draw, FragmentShader, Frame, GraphicsPipelineHandle, ImageDecl, ImageHandle,
    ImageSize, ImageViewDecl, Instance, PhysicalDevice, PhysicalDeviceInfo, PipelineBlendDecl,
    PresentOutcome, RasterPipelineDecl, RenderApi, SamplerDecl, Swapchain, Sync, SyncHandle,
    VertexShader, VulkanDecl, VulkanHandle,
};

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
fn surface(
    _: Api<'_>,
    _: RenderApi<'_>,
    _: Descriptor,
    _: Attachment,
    _: Draw,
    _: BufferDecl<'_>,
    _: BufferHandle,
    _: BufferSlice,
    _: DeviceAddress,
    _: Device,
    _: Frame<'_>,
    _: SamplerDecl,
    _: Anisotropy,
    _: ImageDecl<'_>,
    _: ImageHandle,
    _: ImageSize,
    _: ImageViewDecl,
    _: Instance,
    _: PhysicalDevice<'_>,
    _: PhysicalDeviceInfo,
    _: VulkanDecl<'_>,
    _: AttachmentLayoutDecl<'_>,
    _: ComputePipelineHandle,
    _: ComputeShader<'_>,
    _: FragmentShader<'_>,
    _: GraphicsPipelineHandle,
    _: PipelineBlendDecl,
    _: RasterPipelineDecl<'_>,
    _: VertexShader<'_>,
    _: Acquired<'_>,
    _: AcquiredImage<'_>,
    _: PresentOutcome,
    _: Swapchain,
    _: Sync,
    _: SyncHandle,
    _: BackendError,
    _: vk::Format,
) {
}

fn _handle<T: VulkanHandle>() {}

#[test]
fn public_surface_is_nameable() {}
