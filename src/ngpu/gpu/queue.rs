use super::GPUCommandBuffer;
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
}
