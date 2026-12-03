use std::num::NonZero;

use super::{
    GPUBuffer, GPUBufferBinding, GPUExternalTexture, GPUSampler, GPUTexture, GPUTextureView,
};
use napi::bindgen_prelude::{ClassInstance, Either6};
use napi_derive::napi;

#[napi(js_name = "GPUBindGroup")]
pub struct GPUBindGroup(#[napi(skip)] pub wgpu::BindGroup);

#[napi(object, js_name = "GPUBindGroupDescriptor")]
pub struct GPUBindGroupDescriptor {
    pub label: Option<String>,
    pub layout: ClassInstance<'static, GPUBindGroupLayout>,
    pub entries: Vec<GPUBindGroupEntry>,
}

#[napi(object, js_name = "GPUBindGroupEntry")]
pub struct GPUBindGroupEntry {
    pub binding: u32,
    pub resource: Either6<
        GPUBufferBinding<'static>,
        ClassInstance<'static, GPUBuffer>,
        ClassInstance<'static, GPUExternalTexture>,
        ClassInstance<'static, GPUTextureView>,
        ClassInstance<'static, GPUSampler>,
        ClassInstance<'static, GPUTexture>,
    >,
}

#[napi(js_name = "GPUBindGroupLayout")]
pub struct GPUBindGroupLayout(#[napi(skip)] pub wgpu::BindGroupLayout);

#[napi(object, js_name = "GPUBindGroupLayoutDescriptor")]
pub struct GPUBindGroupLayoutDescriptor {
    pub label: Option<String>,
    pub entries: Vec<GPUBindGroupLayoutEntry>,
}

#[derive(Clone)]
#[napi(object, js_name = "GPUBindGroupLayoutEntry")]
pub struct GPUBindGroupLayoutEntry {
    pub binding: u32,
    pub visibility: u32,
    pub buffer: Option<GPUBufferBindingLayout>,
    pub external_texture: Option<GPUExternalTextureBindingLayout>,
    pub sampler: Option<GPUSamplerBindingLayout>,
    pub storage_texture: Option<GPUStorageTextureBindingLayout>,
    pub texture: Option<GPUTextureBindingLayout>,
}

impl TryFrom<GPUBindGroupLayoutEntry> for wgpu::BindGroupLayoutEntry {
    type Error = anyhow::Error;

    fn try_from(value: GPUBindGroupLayoutEntry) -> Result<Self, Self::Error> {
        let ty = if let Some(buffer) = value.buffer {
            wgpu::BindingType::try_from(buffer)?
        } else if let Some(texture) = value.external_texture {
            wgpu::BindingType::try_from(texture)?
        } else if let Some(sampler) = value.sampler {
            wgpu::BindingType::try_from(sampler)?
        } else if let Some(texture) = value.storage_texture {
            wgpu::BindingType::try_from(texture)?
        } else if let Some(texture) = value.texture {
            wgpu::BindingType::try_from(texture)?
        } else {
            anyhow::bail!("No valid bind group entry");
        };

        Ok(Self {
            binding: value.binding,
            visibility: wgpu::ShaderStages::from_bits(value.visibility).unwrap(),
            ty,
            count: None,
        })
    }
}

#[derive(Clone)]
#[napi(object, js_name = "GPUBufferBindingLayout")]
pub struct GPUBufferBindingLayout {
    #[napi(js_name = "type")]
    pub buffer_type: Option<String>,
    pub min_binding_size: Option<u32>,
    pub has_dynamic_offset: Option<bool>,
}

impl TryFrom<GPUBufferBindingLayout> for wgpu::BindingType {
    type Error = anyhow::Error;

    fn try_from(value: GPUBufferBindingLayout) -> Result<Self, Self::Error> {
        Ok(Self::Buffer {
            ty: match value.buffer_type {
                Some(v) => match v.as_str() {
                    "uniform" => wgpu::BufferBindingType::Uniform,
                    "storage" => wgpu::BufferBindingType::Storage { read_only: false },
                    "read-only-storage" => wgpu::BufferBindingType::Storage { read_only: true },
                    _ => panic!("Invalid buffer binding type"),
                },
                None => wgpu::BufferBindingType::Uniform,
            },
            has_dynamic_offset: match value.has_dynamic_offset {
                Some(v) => v,
                None => false,
            },
            min_binding_size: match value.min_binding_size {
                Some(v) => NonZero::new(v as u64),
                None => None,
            },
        })
    }
}

#[derive(Clone)]
#[napi(object, js_name = "GPUExternalTextureBindingLayout")]
pub struct GPUExternalTextureBindingLayout {}

impl TryFrom<GPUExternalTextureBindingLayout> for wgpu::BindingType {
    type Error = anyhow::Error;

    fn try_from(_value: GPUExternalTextureBindingLayout) -> Result<Self, Self::Error> {
        Ok(Self::ExternalTexture)
    }
}

#[derive(Clone)]
#[napi(object, js_name = "GPUSamplerBindingLayout")]
pub struct GPUSamplerBindingLayout {
    #[napi(js_name = "type")]
    pub buffer_type: Option<String>,
}

impl TryFrom<GPUSamplerBindingLayout> for wgpu::BindingType {
    type Error = anyhow::Error;

    fn try_from(value: GPUSamplerBindingLayout) -> Result<Self, Self::Error> {
        Ok(Self::Sampler(match value.buffer_type {
            Some(v) => match v.as_str() {
                "comparison" => wgpu::SamplerBindingType::Comparison,
                "filtering" => wgpu::SamplerBindingType::Filtering,
                "non-filtering" => wgpu::SamplerBindingType::NonFiltering,
                _ => panic!("Invalid sampler binding layout type"),
            },
            None => wgpu::SamplerBindingType::Filtering,
        }))
    }
}

#[derive(Clone)]
#[napi(object, js_name = "GPUStorageTextureBindingLayout")]
pub struct GPUStorageTextureBindingLayout {
    pub access: Option<String>,
    pub format: String,
    pub view_dimension: Option<String>,
}

impl TryFrom<GPUStorageTextureBindingLayout> for wgpu::BindingType {
    type Error = anyhow::Error;

    fn try_from(value: GPUStorageTextureBindingLayout) -> Result<Self, Self::Error> {
        Ok(Self::StorageTexture {
            access: match value.access {
                None => wgpu::StorageTextureAccess::WriteOnly,
                Some(v) => match v.as_str() {
                    "read-only" => wgpu::StorageTextureAccess::ReadOnly,
                    "read-write" => wgpu::StorageTextureAccess::ReadWrite,
                    "write-only" => wgpu::StorageTextureAccess::WriteOnly,
                    _ => panic!("Invalid storage texture access"),
                },
            },
            format: serde_plain::from_str(&value.format)?,
            view_dimension: match value.view_dimension {
                None => wgpu::TextureViewDimension::D2,
                Some(v) => match v.as_str() {
                    "1d" => wgpu::TextureViewDimension::D1,
                    "2d" => wgpu::TextureViewDimension::D2,
                    "2d-array" => wgpu::TextureViewDimension::D2Array,
                    "cube" => wgpu::TextureViewDimension::Cube,
                    "cube-array" => wgpu::TextureViewDimension::CubeArray,
                    "3d" => wgpu::TextureViewDimension::D3,
                    _ => panic!("Invalid texture view dimension"),
                },
            },
        })
    }
}

#[derive(Clone)]
#[napi(object, js_name = "GPUTextureBindingLayout")]
pub struct GPUTextureBindingLayout {
    pub multisampled: Option<bool>,
    pub sample_type: Option<String>,
    pub view_dimension: Option<String>,
}

impl TryFrom<GPUTextureBindingLayout> for wgpu::BindingType {
    type Error = anyhow::Error;

    fn try_from(value: GPUTextureBindingLayout) -> Result<Self, Self::Error> {
        Ok(Self::Texture {
            sample_type: match value.sample_type {
                None => wgpu::TextureSampleType::Float { filterable: true },
                Some(v) => match v.as_str() {
                    "depth" => wgpu::TextureSampleType::Depth,
                    "float" => wgpu::TextureSampleType::Float { filterable: true },
                    "sint" => wgpu::TextureSampleType::Sint,
                    "uint" => wgpu::TextureSampleType::Uint,
                    "unfilterable-float" => wgpu::TextureSampleType::Float { filterable: false },
                    _ => panic!("Invalid texture sample type"),
                },
            },
            multisampled: match value.multisampled {
                Some(v) => v,
                None => false,
            },
            view_dimension: match value.view_dimension {
                None => wgpu::TextureViewDimension::D2,
                Some(v) => match v.as_str() {
                    "1d" => wgpu::TextureViewDimension::D1,
                    "2d" => wgpu::TextureViewDimension::D2,
                    "2d-array" => wgpu::TextureViewDimension::D2Array,
                    "cube" => wgpu::TextureViewDimension::Cube,
                    "cube-array" => wgpu::TextureViewDimension::CubeArray,
                    "3d" => wgpu::TextureViewDimension::D3,
                    _ => panic!("Invalid texture view dimension"),
                },
            },
        })
    }
}
