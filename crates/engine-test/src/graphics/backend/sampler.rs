use std::sync::Arc;

use ::backend::vk;
use ::backend::vulkan::{Device, SamplerDecl};

pub fn sampler_precreated_are_created(device: &Arc<Device>) {
    for address_mode in [
        vk::SamplerAddressMode::REPEAT,
        vk::SamplerAddressMode::CLAMP_TO_BORDER,
        vk::SamplerAddressMode::CLAMP_TO_EDGE,
    ] {
        for decl in [
            SamplerDecl::nearest(),
            SamplerDecl::linear(),
            SamplerDecl::trilinear(),
            SamplerDecl::anisotropic().anisotropy(2),
            SamplerDecl::anisotropic().anisotropy(4),
            SamplerDecl::anisotropic().anisotropy(8),
            SamplerDecl::anisotropic(),
        ] {
            let decl = decl.address_mode(address_mode);
            assert_ne!(
                device.sampler(&decl),
                vk::Sampler::null(),
                "pre-created sampler {decl:?} is null"
            );
        }
    }
}
