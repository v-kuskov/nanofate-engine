use crate::context::Ctx;

pub fn physical_devices_found(context: &Ctx<'_>) {
    let devices = context
        .instance
        .physical_graphics_devices()
        .expect("the physical Gpus of the Vulkan Instance enumerate");
    assert!(
        !devices.is_empty(),
        "physical_graphics_devices must list at least one suitable Gpu, none was found"
    );
    let opened = context.physical.info().to_string();
    assert!(
        devices
            .iter()
            .any(|device| device.info().to_string() == opened),
        "physical_graphics_devices must list the Gpu the Graphics Device was opened from"
    );
}

pub fn physical_device_reports_info(context: &Ctx<'_>) {
    let info = context.physical.info();
    assert!(
        !info.to_string().is_empty(),
        "the info() of a Physical Gpu must print its name, not an empty string"
    );
    let limits = context.physical.limits();
    assert!(
        limits.max_buffer_size > 0,
        "max_buffer_size must be more than 0, or the Gpu holds no buffer at all"
    );
    let alignments = [
        (
            "buffer_copy_offset_alignment",
            limits.buffer_copy_offset_alignment,
        ),
        (
            "buffer_copy_row_pitch_alignment",
            limits.buffer_copy_row_pitch_alignment,
        ),
        ("host_write_alignment", limits.host_write_alignment),
        (
            "uniform_buffer_offset_alignment",
            limits.uniform_buffer_offset_alignment,
        ),
        (
            "storage_buffer_offset_alignment",
            limits.storage_buffer_offset_alignment,
        ),
        (
            "texel_buffer_offset_alignment",
            limits.texel_buffer_offset_alignment,
        ),
        ("scratch_alignment", u64::from(limits.scratch_alignment)),
    ];
    for (name, alignment) in alignments {
        assert!(
            alignment.is_power_of_two(),
            "{name} must be a power of two, not {alignment}"
        );
    }
    assert!(
        limits.max_compute_grid.iter().all(|count| *count > 0),
        "every max_compute_grid dimension must be more than 0, not {:?}",
        limits.max_compute_grid
    );
    assert!(
        limits.max_workgroup_size.iter().all(|size| *size > 0),
        "every max_workgroup_size dimension must be more than 0, not {:?}",
        limits.max_workgroup_size
    );
    let anisotropy = context.physical.max_sampler_anisotropy();
    assert!(
        anisotropy >= 1.0,
        "max_sampler_anisotropy must be at least 1.0, not {anisotropy}"
    );
}

pub fn physical_devices_prefer_discrete(context: &Ctx<'_>) {
    let devices = context
        .instance
        .physical_graphics_devices()
        .expect("the physical Gpus of the Vulkan Instance enumerate");
    assert!(
        !devices.is_empty(),
        "physical_graphics_devices must list at least one suitable Gpu, none was found"
    );
    let mut integrated_seen = false;
    for device in &devices {
        match kind(&device.info().to_string()) {
            Some(Kind::Integrated) => integrated_seen = true,
            Some(Kind::Discrete) => assert!(
                !integrated_seen,
                "physical_graphics_devices must list every discrete Gpu before every integrated one, but {} comes after an integrated Gpu",
                device.info()
            ),
            None => {}
        }
    }
}

pub fn device_limits_match_physical(context: &Ctx<'_>) {
    assert_eq!(
        context.device.limits(),
        context.physical.limits(),
        "GraphicsDevice::limits must report the limits of the Physical Gpu it runs on"
    );
}

#[derive(Clone, Copy)]
enum Kind {
    Discrete,
    Integrated,
}

fn kind(name: &str) -> Option<Kind> {
    const DISCRETE: [&str; 8] = [
        "nvidia",
        "geforce",
        "quadro",
        "tesla",
        "rtx",
        "gtx",
        "radeon rx",
        "arc(tm) a",
    ];
    const INTEGRATED: [&str; 6] = [
        "uhd graphics",
        "intel(r) hd",
        "iris",
        "radeon(tm) graphics",
        "vega",
        "apple m",
    ];
    let name = name.to_lowercase();
    if DISCRETE.iter().any(|marker| name.contains(marker)) {
        Some(Kind::Discrete)
    } else if INTEGRATED.iter().any(|marker| name.contains(marker)) {
        Some(Kind::Integrated)
    } else {
        None
    }
}
