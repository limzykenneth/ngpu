use napi_derive::napi;

#[napi(js_name = "GPUBuffer")]
pub struct GPUBuffer(#[napi(skip)] pub wgpu::Buffer);

#[napi(object)]
pub struct GPUBufferDescriptor {
    pub label: Option<String>,
    pub mapped_at_creation: Option<bool>,
    pub size: f64,
    pub usage: u32,
}
