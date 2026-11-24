use std::sync::Arc;

use engine::vulkan::{Instance, VulkanDecl};

pub fn setup() -> Arc<Instance> {
    Instance::new(VulkanDecl::new("zlogamez", "engine integration test")).unwrap()
}
