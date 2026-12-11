// SPDX-License-Identifier: GPL-3.0-or-later

use std::panic::{AssertUnwindSafe, catch_unwind};

use backend::{BackendError, Format, ImageDecl, ImageSize};

use crate::context::Ctx;

type Shape = fn() -> ImageSize;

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
                ImageDecl::new(Format::R8G8B8A8Unorm, size)
                    .sampled()
                    .transfer_dst(),
            )
            .unwrap_or_else(|error| {
                panic!("a sampled {shape} Image must be creatable, not {error:?}")
            });
        assert_eq!(
            context.device.image_size(image).expect("the Image is live"),
            size,
            "image_size must report the ImageSize a {shape} Image was declared with"
        );
        context.device.destroy_image(image);
    }
    context.pump();
}

pub fn image_format_roundtrip(context: &Ctx<'_>) {
    let size = ImageSize::image2d(64, 64);
    for format in [
        Format::R8G8B8A8Unorm,
        Format::B8G8R8A8Srgb,
        Format::R16G16B16A16Sfloat,
        Format::R32Sfloat,
        Format::Bc1RgbaUnorm,
        Format::Bc7RgbaUnormSrgb,
    ] {
        let image = context
            .device
            .create_image(ImageDecl::new(format, size).sampled().transfer_dst())
            .unwrap_or_else(|error| {
                panic!("a sampled {format:?} Image must be creatable, not {error:?}")
            });
        assert_eq!(
            context
                .device
                .image_format(image)
                .expect("the Image is live"),
            format,
            "image_format must report the Format the Image was declared with"
        );
        assert_eq!(
            context.device.image_size(image).expect("the Image is live"),
            size,
            "image_size must report the ImageSize the Image was declared with"
        );
        context.device.destroy_image(image);
    }
    for format in [Format::Depth32Float, Format::Depth24UnormStencil8] {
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
        assert_eq!(
            context
                .device
                .image_format(image)
                .expect("the Image is live"),
            format,
            "image_format must report the depth Format the Image was declared with"
        );
        context.device.destroy_image(image);
    }
    context.pump();
}

pub fn image_mip_chain_bounds(context: &Ctx<'_>) {
    let size = ImageSize::image2d(64, 64);
    let full_chain = 7;
    for mip_levels in [1, 2, full_chain] {
        let image = context
            .device
            .create_image(
                ImageDecl::new(Format::R8G8B8A8Unorm, size)
                    .sampled()
                    .mip_levels(mip_levels),
            )
            .unwrap_or_else(|error| {
                panic!("{mip_levels} mip levels of a 64x64 Image must be accepted, not {error:?}")
            });
        assert_eq!(
            context.device.image_size(image).expect("the Image is live"),
            size,
            "the mip count must not change the ImageSize an Image reports"
        );
        context.device.destroy_image(image);
    }
    for mip_levels in [0, full_chain + 1] {
        let created = catch_unwind(AssertUnwindSafe(|| {
            context.device.create_image(
                ImageDecl::new(Format::R8G8B8A8Unorm, size)
                    .sampled()
                    .mip_levels(mip_levels),
            )
        }));
        assert!(
            created.is_err(),
            "create_image must panic on {mip_levels} mip levels of a 64x64 Image, whose full chain is {full_chain} levels"
        );
    }
    context.pump();
}

pub fn image_requires_usage_panics(context: &Ctx<'_>) {
    let created = catch_unwind(AssertUnwindSafe(|| {
        context.device.create_image(ImageDecl::new(
            Format::R8G8B8A8Unorm,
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

pub fn image_destroy_invalidates_handle(context: &Ctx<'_>) {
    let format = Format::R8G8B8A8Unorm;
    let size = ImageSize::image2d(32, 32);
    let image = context
        .device
        .create_image(ImageDecl::new(format, size).sampled())
        .expect("a sampled Image is created");
    context.device.destroy_image(image);
    assert_eq!(
        context
            .device
            .image_size(image)
            .expect("destruction is deferred to the Frame border"),
        size,
        "a destroyed Image must still report its size until the Frame border"
    );
    assert_eq!(
        context
            .device
            .image_format(image)
            .expect("destruction is deferred to the Frame border"),
        format,
        "a destroyed Image must still report its format until the Frame border"
    );
    context.pump();
    let error = context
        .device
        .image_size(image)
        .expect_err("an Image destroyed before the Frame border is invalid after it");
    assert!(
        matches!(error, BackendError::InvalidImageHandle(handle) if handle == image),
        "image_size must report InvalidImageHandle for the destroyed Image, not {error:?}"
    );
}

pub fn image_invalid_handle_errors(context: &Ctx<'_>) {
    let image = context
        .device
        .create_image(ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(16, 16)).sampled())
        .expect("a sampled Image is created");
    context.device.destroy_image(image);
    context.pump();
    let error = context
        .device
        .image_size(image)
        .expect_err("a destroyed Image is invalid");
    assert!(
        matches!(error, BackendError::InvalidImageHandle(handle) if handle == image),
        "image_size must report InvalidImageHandle, not {error:?}"
    );
    let error = context
        .device
        .image_format(image)
        .expect_err("a destroyed Image is invalid");
    assert!(
        matches!(error, BackendError::InvalidImageHandle(handle) if handle == image),
        "image_format must report InvalidImageHandle, not {error:?}"
    );
    context.device.destroy_image(image);
}
