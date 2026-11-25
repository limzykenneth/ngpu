use napi::bindgen_prelude::ClassInstance;
use napi_derive::napi;
use std::num::NonZero;

#[napi(js_name = "GPUBuffer")]
pub struct GPUBuffer(#[napi(skip)] pub wgpu::Buffer);

impl<'a> TryFrom<&'a GPUBuffer> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUBuffer) -> Result<Self, Self::Error> {
        Ok(Self::Buffer(wgpu::BufferBinding {
            buffer: &value.0,
            offset: 0,
            size: None,
        }))
    }
}

#[napi(object, js_name = "GPUBufferDescriptor")]
pub struct GPUBufferDescriptor {
    pub label: Option<String>,
    pub mapped_at_creation: Option<bool>,
    pub size: f64,
    pub usage: u32,
}

#[napi(object, js_name = "GPUBufferBinding")]
pub struct GPUBufferBinding<'a> {
    pub buffer: ClassInstance<'a, GPUBuffer>,
    pub offset: Option<u32>,
    pub size: Option<u32>,
}

impl<'a> TryFrom<&'a GPUBufferBinding<'a>> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUBufferBinding) -> Result<Self, Self::Error> {
        Ok(Self::Buffer(wgpu::BufferBinding {
            buffer: &value.buffer.as_ref().0,
            offset: value.offset.unwrap_or(0) as u64,
            size: match value.size {
                Some(v) => NonZero::new(v as u64),
                None => None,
            },
        }))
    }
}
