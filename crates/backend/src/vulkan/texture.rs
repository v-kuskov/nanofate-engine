use std::slice;

use ash::vk;
use containers::{Handle, SparsePool, decl_handle};

use crate::{
    BackendError,
    temp_list::TempList,
    vulkan::{GraphicsDevice, ImageAspect, ImageHandle},
};

pub(crate) const TEXTURE_BINDING: u32 = 0;

decl_handle!(pub struct TextureHandle);

pub(crate) type TexturePool = SparsePool<TextureHandle, ImageHandle>;

impl GraphicsDevice {
    /// Adds an Image to the Resource Table and returns the handle that names it in shaders.
    pub fn create_texture(&self, image: ImageHandle) -> TextureHandle {
        let handle = self.textures.write().insert(image);
        self.dirty_textures.lock().insert(handle);
        handle
    }

    /// Replaces the Image a handle names in the Resource Table. Does nothing when `handle` is not
    /// live.
    pub fn update_texture(&self, handle: TextureHandle, image: ImageHandle) {
        if self.textures.write().replace(handle, image).is_some() {
            self.dirty_textures.lock().insert(handle);
        }
    }

    /// Queues a handle for removal from the Resource Table.
    pub fn destroy_texture(&self, handle: TextureHandle) {
        self.textures_to_destroy.lock().insert(handle);
    }

    pub(crate) fn update_texture_descriptors(&self) -> Result<(), BackendError> {
        let mut dirty = self.dirty_textures.lock();
        if dirty.is_empty() {
            return Ok(());
        }

        let textures = self.textures.read();
        let images = self.images.read();
        let image_infos = TempList::new();
        let mut writes = Vec::with_capacity(dirty.len());

        for handle in dirty.drain() {
            let Some(&image) = textures.get(handle) else {
                continue;
            };
            let image = images
                .get(image)
                .ok_or(BackendError::InvalidImageHandle(image))?;
            let view = image.view_or_create(self.raw(), ImageAspect::Color)?;
            writes.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(self.bindless_descriptor_set)
                    .dst_binding(TEXTURE_BINDING)
                    .dst_array_element(handle.index() as u32)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .image_info(slice::from_ref(
                        image_infos.add(
                            vk::DescriptorImageInfo::default()
                                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                                .image_view(view),
                        ),
                    )),
            );
        }

        unsafe { self.raw().update_descriptor_sets(&writes, &[]) };

        Ok(())
    }
}
