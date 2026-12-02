use containers::{SparsePool, decl_handle};

use crate::vulkan::{GraphicsDevice, ImageHandle};

decl_handle!(pub struct TextureHandle);

pub(crate) type TexturePool = SparsePool<TextureHandle, ImageHandle>;

impl GraphicsDevice {
    pub fn create_texture(&self, image: ImageHandle) -> TextureHandle {
        let handle = self.textures.write().insert(image);
        self.dirty_textures.lock().insert(handle);
        handle
    }

    pub fn update_texture(&self, handle: TextureHandle, image: ImageHandle) {
        if let Some(_) = self.textures.write().replace(handle, image) {
            self.dirty_textures.lock().insert(handle);
        }
    }

    pub fn destroy_texture(&self, handle: TextureHandle) {
        self.textures_to_destroy.lock().insert(handle);
    }

    pub(crate) fn update_texture_descriptors(&self) {
        // Drain dirty textures
        // Prepare update for bindless descriptor set for every dirty texture (create view and stuff)
        // Do one descriptor set update if any updates needed.
    }
}
