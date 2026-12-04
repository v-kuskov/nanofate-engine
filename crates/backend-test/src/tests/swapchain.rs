use backend::BackendError;

use crate::context::Ctx;

pub fn swapchain_requires_surface(context: &Ctx<'_>) {
    let error = context
        .device
        .create_swapchain()
        .expect_err("a headless Graphics Device has no surface to create a Swapchain over");
    assert!(
        matches!(error, BackendError::NoSurface),
        "create_swapchain must report BackendError::NoSurface without a surface, not {error:?}"
    );
}
