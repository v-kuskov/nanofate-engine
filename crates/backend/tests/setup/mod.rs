use std::sync::Arc;

use backend::vulkan::{Instance, VulkanDecl};

pub fn setup() -> Arc<Instance> {
    Instance::new(VulkanDecl::new("zlogamez", "engine integration test")).unwrap()
}
