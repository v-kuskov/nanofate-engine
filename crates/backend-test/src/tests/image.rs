// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of Image creation: the shape and Format an Image reports, its mip chain, and the views
//! the Gpu keeps for it.

use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{ImageDecl, ImageSize, ImageViewDecl, vk};

use crate::context::Ctx;

type Shape = fn() -> ImageSize;

/// The view declaration of the color aspect of an Image, over its whole mip chain and layers.
fn color_view_decl(format: Option<vk::Format>) -> ImageViewDecl {
    ImageViewDecl {
        format,
        aspect: vk::ImageAspectFlags::COLOR,
        base_array_level: None,
        layer_count: None,
        base_mip_level: None,
        level_count: None,
    }
}

pub fn image_shapes_and_extents(context: &Ctx<'_>) {
    let shapes = [
        ("1D", ImageSize::image1d(64), [64, 1, 1], 1),
        ("1D array", ImageSize::image1d_array(64, 3), [64, 1, 1], 3),
        ("2D", ImageSize::image2d(32, 16), [32, 16, 1], 1),
        (
            "2D array",
            ImageSize::image2d_array(32, 16, 4),
            [32, 16, 1],
            4,
        ),
        ("cube", ImageSize::image_cube(16, 16), [16, 16, 1], 6),
        ("3D", ImageSize::image3d(8, 4, 2), [8, 4, 2], 1),
    ];
    let mut created = Vec::new();
    for (shape, size, extent, layers) in shapes {
        assert_eq!(
            size.extent(),
            extent,
            "the extent of a {shape} Image must hold the dimensions its shape uses and one for the rest"
        );
        assert_eq!(
            size.layers(),
            layers,
            "the layer count of a {shape} Image must be its declared layers, six for a cube, one otherwise"
        );
        let image = context
            .device
            .create_image(
                ImageDecl::new(vk::Format::R8G8B8A8_UNORM, size)
                    .sampled()
                    .transfer_dst(),
            )
            .unwrap_or_else(|error| {
                panic!("a sampled {shape} Image must be creatable, not {error:?}")
            });
        created.push((shape, size, image));
    }
    context.resolve(move |resolver| {
        for (shape, size, image) in created {
            assert_eq!(
                resolver.image_size(image).expect("the Image is live"),
                size,
                "image_size must report the ImageSize a {shape} Image was declared with"
            );
        }
    });
}

pub fn image_format_roundtrip(context: &Ctx<'_>) {
    let size = ImageSize::image2d(64, 64);
    let mut sampled = Vec::new();
    for format in [
        vk::Format::R8G8B8A8_UNORM,
        vk::Format::B8G8R8A8_SRGB,
        vk::Format::R16G16B16A16_SFLOAT,
        vk::Format::R32_SFLOAT,
    ] {
        let image = context
            .device
            .create_image(ImageDecl::new(format, size).sampled().transfer_dst())
            .unwrap_or_else(|error| {
                panic!("a sampled {format:?} Image must be creatable, not {error:?}")
            });
        sampled.push((format, image));
    }
    let mut depth = Vec::new();
    for format in [vk::Format::D32_SFLOAT, vk::Format::D24_UNORM_S8_UINT] {
        let image = context
            .device
            .create_image(
                ImageDecl::new(format, size)
                    .depth_attachment()
                    .transfer_src(),
            )
            .unwrap_or_else(|error| {
                panic!("a depth {format:?} Image must be creatable, not {error:?}")
            });
        depth.push((format, image));
    }
    let live = sampled.clone();
    let depths = depth.clone();
    context.resolve(move |resolver| {
        for (format, image) in live.iter().chain(&depths) {
            assert_eq!(
                resolver.image_format(*image).expect("the Image is live"),
                *format,
                "image_format must report the Format the Image was declared with"
            );
            assert_eq!(
                resolver.image_size(*image).expect("the Image is live"),
                size,
                "image_size must report the ImageSize the Image was declared with"
            );
        }
    });
    for (_, image) in sampled.into_iter().chain(depth) {
        context.device.destroy_image(image);
    }
}

pub fn image_mip_chain_bounds(context: &Ctx<'_>) {
    let size = ImageSize::image2d(64, 64);
    let full_chain = 7;
    let mut created = Vec::new();
    for mip_levels in [1, 2, full_chain] {
        let image = context
            .device
            .create_image(
                ImageDecl::new(vk::Format::R8G8B8A8_UNORM, size)
                    .sampled()
                    .mip_levels(mip_levels),
            )
            .unwrap_or_else(|error| {
                panic!("{mip_levels} mip levels of a 64x64 Image must be accepted, not {error:?}")
            });
        created.push(image);
    }
    context.resolve(move |resolver| {
        for image in created {
            assert_eq!(
                resolver.image_size(image).expect("the Image is live"),
                size,
                "the mip count must not change the ImageSize an Image reports"
            );
        }
    });
    for mip_levels in [0, full_chain + 1] {
        let created = catch_unwind(AssertUnwindSafe(|| {
            context.device.create_image(
                ImageDecl::new(vk::Format::R8G8B8A8_UNORM, size)
                    .sampled()
                    .mip_levels(mip_levels),
            )
        }));
        assert!(
            created.is_err(),
            "create_image must panic on {mip_levels} mip levels of a 64x64 Image, whose full chain is {full_chain} levels"
        );
    }
}

pub fn image_requires_usage_panics(context: &Ctx<'_>) {
    let created = catch_unwind(AssertUnwindSafe(|| {
        context.device.create_image(ImageDecl::new(
            vk::Format::R8G8B8A8_UNORM,
            ImageSize::image2d(16, 16),
        ))
    }));
    assert!(
        created.is_err(),
        "create_image must panic when no usage was chained onto the ImageDecl"
    );
}

pub fn image_zero_dimension_panics(_context: &Ctx<'_>) {
    let shapes: [(&str, Shape); 8] = [
        ("image1d", || ImageSize::image1d(0)),
        ("image1d_array width", || ImageSize::image1d_array(0, 2)),
        ("image1d_array layers", || ImageSize::image1d_array(8, 0)),
        ("image2d width", || ImageSize::image2d(0, 8)),
        ("image2d height", || ImageSize::image2d(8, 0)),
        ("image2d_array layers", || ImageSize::image2d_array(8, 8, 0)),
        ("image_cube", || ImageSize::image_cube(0, 0)),
        ("image3d depth", || ImageSize::image3d(8, 8, 0)),
    ];
    for (shape, make) in shapes {
        let made = catch_unwind(AssertUnwindSafe(make));
        assert!(
            made.is_err(),
            "ImageSize::{shape} must panic on a zero dimension"
        );
    }
}

pub fn image_view_is_cached(context: &Ctx<'_>) {
    let image = context
        .device
        .create_image(
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(32, 32))
                .sampled()
                .transfer_dst(),
        )
        .expect("a sampled Image is created");
    context.resolve(move |resolver| {
        let color = color_view_decl(None);
        let first = resolver
            .image_view(image, color)
            .expect("the color Image View is created");
        assert_eq!(
            resolver
                .image_view(image, color)
                .expect("the second request for the same view is answered"),
            first,
            "an Image must keep the view it created, so the same declaration returns the same view"
        );
        let reformatted = resolver
            .image_view(image, color_view_decl(Some(vk::Format::R8G8B8A8_SRGB)))
            .expect("the reformatted Image View is created");
        assert_ne!(
            reformatted, first,
            "a different view declaration must create a different view"
        );
    });
    context.device.destroy_image(image);
}
