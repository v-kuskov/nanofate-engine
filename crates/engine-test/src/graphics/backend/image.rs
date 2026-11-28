use std::sync::Arc;

use backend::vk::{self, Handle};

use ::backend::vulkan::{Device, ImageDecl, ImageSize, ImageViewDecl};

type UsageFn = fn(ImageDecl<'static>) -> ImageDecl<'static>;

const USAGES: [(&str, vk::Format, UsageFn); 7] = [
    ("sampled", vk::Format::R8G8B8A8_UNORM, ImageDecl::sampled),
    ("storage", vk::Format::R8G8B8A8_UNORM, ImageDecl::storage),
    (
        "color_attachment",
        vk::Format::R8G8B8A8_UNORM,
        ImageDecl::color_attachment,
    ),
    (
        "depth_attachment",
        vk::Format::D32_SFLOAT,
        ImageDecl::depth_attachment,
    ),
    (
        "transfer_src",
        vk::Format::R8G8B8A8_UNORM,
        ImageDecl::transfer_src,
    ),
    (
        "transfer_dst",
        vk::Format::R8G8B8A8_UNORM,
        ImageDecl::transfer_dst,
    ),
    ("all", vk::Format::R8G8B8A8_UNORM, all_usages),
];

fn all_usages(decl: ImageDecl<'static>) -> ImageDecl<'static> {
    decl.sampled()
        .storage()
        .color_attachment()
        .transfer_src()
        .transfer_dst()
}

fn sizes() -> [(&'static str, ImageSize); 6] {
    [
        ("1d", ImageSize::image1d(64)),
        ("1d_array", ImageSize::image1d_array(64, 4)),
        ("2d", ImageSize::image2d(64, 32)),
        ("2d_array", ImageSize::image2d_array(64, 32, 4)),
        ("cube", ImageSize::image_cube(64, 64)),
        ("3d", ImageSize::image3d(64, 32, 8)),
    ]
}

pub fn image_create_size_usage_matrix(device: &Arc<Device>) {
    for (size_name, size) in sizes() {
        for &(usage_name, format, usage) in &USAGES {
            let decl = usage(ImageDecl::new(format, size));
            let context = format!("{size_name}/{usage_name}");
            let _ = device
                .create_image(decl)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
    }
}

pub fn image_view_create(device: &Arc<Device>) {
    for (size_name, size) in sizes() {
        let image = device
            .create_image(
                ImageDecl::new(vk::Format::R8G8B8A8_UNORM, size)
                    .sampled()
                    .mip_levels(2),
            )
            .unwrap_or_else(|error| panic!("{size_name}: {error}"));
        let full = image
            .get_or_create_view(ImageViewDecl::new(vk::ImageAspectFlags::COLOR))
            .unwrap_or_else(|error| panic!("{size_name}: full view: {error}"));
        assert!(!full.is_null(), "{size_name}: null full view");
        let again = image
            .get_or_create_view(ImageViewDecl::new(vk::ImageAspectFlags::COLOR))
            .unwrap_or_else(|error| panic!("{size_name}: full view again: {error}"));
        assert_eq!(full, again, "{size_name}: cached view");
        let single = image
            .get_or_create_view(
                ImageViewDecl::new(vk::ImageAspectFlags::COLOR)
                    .base_mip_level(1)
                    .level_count(1),
            )
            .unwrap_or_else(|error| panic!("{size_name}: single view: {error}"));
        assert_ne!(full, single, "{size_name}: distinct view");
    }
}
