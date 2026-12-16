// SPDX-License-Identifier: GPL-3.0-or-later

use std::slice;

use ash::vk;
use containers::{Handle, SparsePool, decl_handle};

use crate::{
    BackendError,
    temp_list::TempList,
    vulkan::{GraphicsDevice, ImageHandle, ImageViewDecl},
};

pub(crate) const TEXTURE_BINDING: u32 = 0;

/// Whether `format` carries a color aspect a slot of the Resource Table can read.
fn has_color_aspect(format: vk::Format) -> bool {
    !matches!(
        format,
        vk::Format::D16_UNORM
            | vk::Format::D32_SFLOAT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
            | vk::Format::S8_UINT
    )
}

decl_handle!(
    /// A slot of the Resource Table that a shader reads a sampled Image from.
    ///
    /// The Resource Table is set 0, binding 0, and a handle's index is the array element a shader
    /// names, so a texture stays usable across pipelines and recordings.
    /// [`GraphicsDevice::create_texture`] mints a handle, [`GraphicsDevice::update_texture`] points
    /// one at another Image, and [`GraphicsDevice::destroy_texture`] retires it.
    ///
    /// A handle does not own the Image: the Image has to outlive it.
    pub struct TextureHandle
);

pub(crate) type TexturePool = SparsePool<TextureHandle, ImageHandle>;

/// Builds the Texture pool, limited to the slots of the Resource Table.
///
/// The Resource Table has `capacity` descriptors, so the pool refuses a slot beyond that and a
/// descriptor index never exceeds the descriptor array.
pub(crate) fn texture_pool(capacity: u32) -> TexturePool {
    SparsePool::with_limit(capacity as usize)
        .expect("the Resource Table capacity fits a TextureHandle index")
}

impl GraphicsDevice {
    /// Adds an Image to the Resource Table and returns the handle that names it in shaders.
    ///
    /// The table is brought up to date when the next recording starts, so a handle minted now is
    /// readable by the work recorded after it. An Image that is live and sampled is what the table
    /// holds; nothing else about it is required.
    ///
    /// # Errors
    ///
    /// [`BackendError::TooManyObjects`] when the Resource Table has no free slot.
    ///
    /// # Panics
    ///
    /// When `image` has no color aspect or does not permit a shader read.
    pub fn create_texture(&self, image: ImageHandle) -> Result<TextureHandle, BackendError> {
        self.assert_sampleable(None, image);
        let handle = self
            .textures
            .write()
            .insert(image)
            .map_err(|_| BackendError::TooManyObjects)?;
        self.dirty_textures.lock().insert(handle);
        Ok(handle)
    }

    /// Replaces the Image a handle names in the Resource Table. Does nothing when `handle` is not
    /// live.
    ///
    /// The replacement reaches shaders when the next recording starts, the same as a handle
    /// [`create_texture`](GraphicsDevice::create_texture) minted.
    ///
    /// # Panics
    ///
    /// When `image` has no color aspect or does not permit a shader read.
    pub fn update_texture(&self, handle: TextureHandle, image: ImageHandle) {
        self.assert_sampleable(Some(handle), image);
        if self.textures.write().replace(handle, image).is_some() {
            self.dirty_textures.lock().insert(handle);
        }
    }

    /// Panics unless `image` is a live Image a slot can read.
    fn assert_sampleable(&self, slot: Option<TextureHandle>, image: ImageHandle) {
        let pools = self.pools.read();
        let Some(data) = pools.images.get(image) else {
            return;
        };
        let at = match slot {
            Some(slot) => format!("texture slot {slot:?}"),
            None => "a texture slot".to_string(),
        };
        assert!(
            has_color_aspect(data.format),
            "{at} reads the color aspect, and {image:?} has none"
        );
        assert!(
            data.usage.contains(vk::ImageUsageFlags::SAMPLED),
            "{at} needs a sampled Image, and {image:?} has no sampled usage"
        );
    }

    /// Queues a handle for removal from the Resource Table.
    ///
    /// The slot is emptied once the Gpu finished the work that could read it, so work already
    /// recorded keeps its texture and a handle minted afterwards reuses the slot.
    pub fn destroy_texture(&self, handle: TextureHandle) {
        self.textures_to_destroy.lock().insert(handle);
    }

    pub(crate) fn update_texture_descriptors(&self) -> Result<(), BackendError> {
        let mut dirty = self.dirty_textures.lock();
        if dirty.is_empty() {
            return Ok(());
        }

        let textures = self.textures.read();
        let pools = self.pools.read();
        let image_infos = TempList::new();
        let mut writes = Vec::with_capacity(dirty.len());

        for handle in dirty.drain() {
            let Some(&image) = textures.get(handle) else {
                continue;
            };
            let image = pools
                .images
                .get(image)
                .ok_or(BackendError::InvalidImageHandle(image))?;
            let view = image.get_or_create_view(
                self.raw(),
                ImageViewDecl {
                    format: None,
                    aspect: vk::ImageAspectFlags::COLOR,
                    base_array_level: None,
                    layer_count: None,
                    base_mip_level: None,
                    level_count: None,
                },
            )?;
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

        // SAFETY: every pointer in `writes` reaches a value that outlives the call: the image
        // views live in the `images` pool behind the read guard held above, and the
        // `DescriptorImageInfo` values live in `image_infos`, a local of this function. The
        // target set and the views were created on this device, and every write names binding
        // `TEXTURE_BINDING` with the descriptor type the Resource Table layout declares for it.
        unsafe { self.raw().update_descriptor_sets(&writes, &[]) };

        Ok(())
    }
}
