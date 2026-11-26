use super::{GPUBuffer, GPUCommandBuffer};
use napi_derive::napi;
use std::sync::Arc;

#[napi(js_name = "GPUQueue")]
pub struct GPUQueue(#[napi(skip)] pub Arc<wgpu::Queue>);

#[napi]
impl GPUQueue {
    #[napi]
    pub fn submit(&self, command_buffers: Vec<&mut GPUCommandBuffer>) {
        let command_buffers = command_buffers.into_iter().filter_map(|buf| buf.0.take());
        self.0.submit(command_buffers);
    }

    #[napi]
    pub fn write_buffer(
        &self,
        buffer: &GPUBuffer,
        buffer_offset: u32,
        // NOTE: This needs a bit more test of what is the right type
        data: napi::bindgen_prelude::Buffer,
        // NOTE: Not sure if it is a problem queue don't take all options
        _data_offset: Option<u32>,
        _size: Option<u32>,
    ) {
        self.0
            .write_buffer(&buffer.buffer, buffer_offset as u64, &data);
    }
}
