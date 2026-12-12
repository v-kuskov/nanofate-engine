// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use backend::{
    Barrier, BufferDecl, BufferHandle, CommandBuffer, GraphicsDevice, GraphicsLimits, ImageAccess,
    ImageAspect, ImageCopy, ImageHandle, PhysicalGraphicsDevice, Queue, SubmitHandle, SyncHandle,
    VulkanInstance,
};

/// The Gpu a test runs on, with the helpers every test records and reads work through.
pub struct Ctx<'a> {
    /// The Vulkan Instance the Gpu was opened from.
    pub instance: &'a Arc<VulkanInstance>,
    /// The physical Gpu the Graphics Device runs on.
    pub physical: &'a PhysicalGraphicsDevice<'a>,
    /// The Graphics Device the test records work on.
    pub device: &'a Arc<GraphicsDevice>,
    /// The limits of `device`, copied out once so tests need no repeated query.
    pub limits: GraphicsLimits,
}

impl<'a> Ctx<'a> {
    /// The context of a test running on `device`, opened from `physical`.
    #[must_use]
    pub fn new(
        instance: &'a Arc<VulkanInstance>,
        physical: &'a PhysicalGraphicsDevice<'a>,
        device: &'a Arc<GraphicsDevice>,
    ) -> Self {
        Self {
            instance,
            physical,
            device,
            limits: device.limits(),
        }
    }

    /// Records `record` on the Main queue, submits it, and waits for the Gpu to finish it.
    pub fn run(&self, record: impl FnOnce(&mut CommandBuffer<'_>)) {
        self.run_on(Queue::Main, record);
    }

    /// Records `record` on the queue `queue` plays, submits it, and waits for the Gpu to finish it.
    pub fn run_on(&self, queue: Queue, record: impl FnOnce(&mut CommandBuffer<'_>)) {
        let sync = self.device.create_sync().expect("a Sync is created");
        let point = sync.point().bump();
        let mut command_buffer = self
            .device
            .command_buffer_on(queue)
            .expect("a Command Buffer opens");
        record(&mut command_buffer);
        let submission = command_buffer
            .submit(&[], &[point])
            .expect("the recording submits");
        for point in submission.points() {
            self.device
                .wait_sync(*point)
                .expect("the Gpu reaches the point");
        }
        self.device.destroy_sync(sync);
    }

    /// Opens one Frame and submits it, which marks the Frame and drains everything queued for
    /// Deferred Destruction at the Frame border.
    pub fn pump(&self) {
        self.device
            .frame()
            .expect("a Frame opens")
            .submit(&[])
            .expect("the Frame submits");
    }

    /// Creates an upload Buffer holding `bytes`, written from the host.
    pub fn upload(&self, bytes: &[u8]) -> BufferHandle {
        let buffer = self
            .device
            .create_buffer(BufferDecl::upload(bytes.len() as u32))
            .expect("an upload Buffer is created");
        self.write_bytes(buffer, bytes);
        buffer
    }

    /// Creates a download Buffer of `len` bytes for the Gpu to fill.
    pub fn download(&self, len: usize) -> BufferHandle {
        self.device
            .create_buffer(BufferDecl::download(len as u32))
            .expect("a download Buffer is created")
    }

    /// Writes `bytes` into `buffer` through a host mapping.
    #[allow(
        unsafe_code,
        reason = "a host mapping is the only seam that writes bytes into a Buffer"
    )]
    pub fn write_bytes(&self, buffer: BufferHandle, bytes: &[u8]) {
        let pointer = self
            .device
            .map_buffer::<u8>(buffer)
            .expect("the Buffer maps");
        // SAFETY: `map_buffer` maps the whole Buffer and keeps it mapped until `unmap_buffer`,
        // so `bytes.len()` bytes from `pointer` are inside the mapping when the Buffer holds
        // that many bytes. `write_bytes` takes a `buffer` of at least `bytes.len()` bytes, and
        // every test creates the Buffer from the same length it writes.
        unsafe { std::slice::from_raw_parts_mut(pointer.as_ptr(), bytes.len()) }
            .copy_from_slice(bytes);
        self.device.unmap_buffer(buffer).expect("the Buffer unmaps");
    }

    /// Reads the whole of `buffer` through a host mapping.
    #[allow(
        unsafe_code,
        reason = "a host mapping is the only seam that reads the bytes of a Buffer"
    )]
    pub fn read_bytes(&self, buffer: BufferHandle) -> Vec<u8> {
        let size = self.device.buffer_size(buffer).expect("the Buffer is live") as usize;
        let pointer = self
            .device
            .map_buffer::<u8>(buffer)
            .expect("the Buffer maps");
        // SAFETY: `size` is the size of the live Buffer, read just above, and `map_buffer` maps
        // the whole Buffer until `unmap_buffer`, so `pointer` is valid for `size` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(pointer.as_ptr(), size) }.to_vec();
        self.device.unmap_buffer(buffer).expect("the Buffer unmaps");
        bytes
    }

    /// Copies the 2D color Image `image`, which `from` is the last usage of, into host memory.
    pub fn read_back(
        &self,
        image: ImageHandle,
        from: ImageAccess,
        width: u32,
        height: u32,
    ) -> Vec<u8> {
        let format = self.device.image_format(image).expect("the Image is live");
        let extent = [width, height, 1];
        let buffer = self.download(format.bytes(extent) as usize);
        let copy = ImageCopy::whole_mip(ImageAspect::Color, extent);
        self.run(|command_buffer| {
            command_buffer
                .barrier(&[Barrier::image(
                    image,
                    ImageAspect::Color,
                    from,
                    ImageAccess::TransferRead,
                )])
                .expect("the Image reaches transfer-source layout");
            command_buffer
                .copy_image_to_buffer(image, buffer, &[copy])
                .expect("the Image copies into the download Buffer");
        });
        let bytes = self.read_bytes(buffer);
        self.device.destroy_buffer(buffer);
        bytes
    }

    /// Creates a Sync and returns it with its first point.
    pub fn sync_point(&self) -> (SyncHandle, SubmitHandle) {
        let sync = self.device.create_sync().expect("a Sync is created");
        (sync, sync.point())
    }
}
