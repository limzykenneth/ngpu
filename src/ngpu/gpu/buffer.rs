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

// #[napi(object)]
// pub struct GPUBufferUsage {}
//
// impl GPUBufferUsage {
//     const MAP_READ: u64 = 1;
//     const MAP_WRITE: u64 = 2;
//     const COPY_SRC: u64 = 4;
//     const COPY_DST: u64 = 8;
//     const INDEX: u64 = 16;
//     const VERTEX: u64 = 32;
//     const UNIFORM: u64 = 64;
//     const STORAGE: u64 = 128;
//     const INDIRECT: u64 = 256;
//     const QUERY_RESOLVE: u64 = 512;
// }
