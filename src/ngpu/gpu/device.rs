use crate::ngpu::gpu::texture::GPUTexture;

use super::{
    GPUBindGroup, GPUBindGroupDescriptor, GPUBindGroupLayout, GPUBindGroupLayoutDescriptor,
    GPUBuffer, GPUBufferDescriptor, GPUCommandEncoder, GPUPipelineLayout,
    GPUPipelineLayoutDescriptor, GPUQueue, GPURenderPipeline, GPURenderPipelineDescriptor,
    GPUShaderModule, GPUShaderModuleDescriptor, GPUTextureDescriptor,
};
use napi::bindgen_prelude::{Either, Either5};
use napi_derive::napi;
use std::sync::Arc;

#[napi(js_name = "GPUDevice")]
pub struct GPUDevice {
    #[napi(skip)]
    pub device: wgpu::Device,
    #[napi(skip)]
    pub queue: Arc<wgpu::Queue>,
}

#[napi]
impl GPUDevice {
    #[napi(getter)]
    pub fn queue(&self) -> GPUQueue {
        let queue = Arc::clone(&self.queue);
        GPUQueue(queue)
    }

    #[napi]
    pub fn create_render_pipeline(
        &self,
        descriptor: GPURenderPipelineDescriptor,
    ) -> anyhow::Result<GPURenderPipeline> {
        let label = descriptor.label.as_deref();

        let layout = match descriptor.layout.as_ref() {
            None => None,
            Some(v) => match v {
                Either::A(layout) => Some(&layout.0),
                Either::B(s) => match s.as_str() {
                    "auto" => None,
                    _ => panic!("Invalid layout"),
                },
            },
        };
        let buffers = descriptor.vertex.buffers.as_deref().unwrap_or_default();
        let attributes: Vec<Vec<wgpu::VertexAttribute>> = buffers
            .iter()
            .map(|b| {
                b.attributes
                    .iter()
                    .map(|attr| wgpu::VertexAttribute {
                        format: match attr.format.as_str() {
                            // NOTE: refactor to support all available formats
                            "float32x2" => wgpu::VertexFormat::Float32x2,
                            "float32x3" => wgpu::VertexFormat::Float32x3,
                            "float32x4" => wgpu::VertexFormat::Float32x4,
                            _ => panic!("Unsupported vertex format"),
                        },
                        offset: attr.offset as u64,
                        shader_location: attr.shader_location,
                    })
                    .collect()
            })
            .collect();
        let buffers: Vec<Option<wgpu::VertexBufferLayout>> = buffers
            .iter()
            .zip(attributes.iter())
            .map(|(b, a)| {
                Some(wgpu::VertexBufferLayout {
                    array_stride: b.array_stride as u64,
                    attributes: a.as_slice(),
                    step_mode: match &b.step_mode {
                        Some(s) => match s.as_str() {
                            "vertex" => wgpu::VertexStepMode::Vertex,
                            "instance" => wgpu::VertexStepMode::Instance,
                            _ => wgpu::VertexStepMode::Vertex,
                        },
                        None => wgpu::VertexStepMode::Vertex,
                    },
                })
            })
            .collect();

        let vertex = wgpu::VertexState {
            module: &descriptor.vertex.module.0,
            entry_point: descriptor.vertex.entry_point.as_deref(),
            buffers: buffers.as_slice(),
            // TODO
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        };
        let mut fragment_targets = vec![];
        let fragment = if let Some(fragment) = &descriptor.fragment {
            for t in &fragment.targets {
                let format: wgpu::TextureFormat = serde_plain::from_str(&t.format)?;
                let target = wgpu::ColorTargetState::from(format);
                fragment_targets.push(Some(target));
            }
            Some(wgpu::FragmentState {
                module: &fragment.module.0,
                entry_point: fragment.entry_point.as_deref(),
                targets: &fragment_targets,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            })
        } else {
            None
        };
        let multisample = match descriptor.multisample {
            None => wgpu::MultisampleState::default(),
            Some(v) => wgpu::MultisampleState::try_from(v)?,
        };
        let primitive = if let Some(primitive) = &descriptor.primitive {
            wgpu::PrimitiveState {
                cull_mode: match &primitive.cull_mode {
                    None => None,
                    Some(v) => match v.as_str() {
                        "front" => Some(wgpu::Face::Front),
                        "back" => Some(wgpu::Face::Back),
                        _ => anyhow::bail!("Invalid cull mode"),
                    },
                },
                front_face: serde_plain::from_str(
                    &primitive
                        .front_face
                        .as_ref()
                        .unwrap_or(&"ccw".to_string())
                        .as_str(),
                )?,
                strip_index_format: match &primitive.strip_index_format {
                    None => None,
                    Some(format) => Some(serde_plain::from_str(&format.as_str())?),
                },
                topology: match &primitive.topology {
                    Some(topology) => match topology.as_str() {
                        "line-list" => wgpu::PrimitiveTopology::LineList,
                        "line-strip" => wgpu::PrimitiveTopology::LineStrip,
                        "point-list" => wgpu::PrimitiveTopology::PointList,
                        "triangle-list" => wgpu::PrimitiveTopology::TriangleList,
                        "triangle-strip" => wgpu::PrimitiveTopology::TriangleStrip,
                        _ => anyhow::bail!("Invalid topology"),
                    },
                    None => wgpu::PrimitiveTopology::TriangleList,
                },
                unclipped_depth: primitive.unclipped_depth.unwrap_or(false),
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            }
        } else {
            wgpu::PrimitiveState::default()
        };
        let depth_stencil = match descriptor.depth_stencil {
            Some(v) => Some(wgpu::DepthStencilState::try_from(v)?),
            None => None,
        };

        let descriptor = wgpu::RenderPipelineDescriptor {
            label,
            layout,
            vertex,
            fragment,
            multisample,
            primitive,
            depth_stencil,
            multiview_mask: None,
            cache: None,
        };

        Ok(GPURenderPipeline(
            self.device.create_render_pipeline(&descriptor),
        ))
    }

    #[napi]
    pub fn create_shader_module(&self, descriptor: GPUShaderModuleDescriptor) -> GPUShaderModule {
        let label = descriptor.label.as_deref();
        let source = wgpu::ShaderSource::Wgsl(descriptor.code.into());
        let descriptor = wgpu::ShaderModuleDescriptor { label, source };
        GPUShaderModule(self.device.create_shader_module(descriptor))
    }

    #[napi]
    pub fn create_pipeline_layout(
        &self,
        descriptor: GPUPipelineLayoutDescriptor,
    ) -> GPUPipelineLayout {
        let label = descriptor.label.as_deref();
        let descriptor = wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[],
            immediate_size: 0,
        };
        GPUPipelineLayout(self.device.create_pipeline_layout(&descriptor))
    }

    #[napi]
    pub fn create_command_encoder(&self) -> GPUCommandEncoder {
        let descriptor = wgpu::CommandEncoderDescriptor { label: None };
        let encoder = self.device.create_command_encoder(&descriptor);
        GPUCommandEncoder(Some(encoder))
    }

    #[napi]
    pub fn create_buffer(&self, descriptor: GPUBufferDescriptor) -> anyhow::Result<GPUBuffer> {
        let buffer_descriptor = wgpu::BufferDescriptor {
            label: descriptor.label.as_deref(),
            size: descriptor.size as u64,
            mapped_at_creation: match descriptor.mapped_at_creation {
                Some(v) => v,
                None => false,
            },
            usage: match wgpu::BufferUsages::from_bits(descriptor.usage) {
                Some(usage) => usage,
                None => anyhow::bail!("Invalid buffer usage bitwise flags"),
            },
        };

        Ok(GPUBuffer {
            buffer: self.device.create_buffer(&buffer_descriptor),
        })
    }

    #[napi]
    pub fn create_bind_group(&self, descriptor: GPUBindGroupDescriptor) -> GPUBindGroup {
        let resources: Vec<wgpu::BindingResource> = descriptor
            .entries
            .iter()
            .map(|entry| match &entry.resource {
                // TODO: still need to implement for GPUTexture
                Either5::A(v) => wgpu::BindingResource::try_from(v).unwrap(),
                Either5::B(v) => wgpu::BindingResource::try_from(v.as_ref()).unwrap(),
                Either5::C(v) => wgpu::BindingResource::try_from(v.as_ref()).unwrap(),
                Either5::D(v) => wgpu::BindingResource::try_from(v.as_ref()).unwrap(),
                Either5::E(v) => wgpu::BindingResource::try_from(v.as_ref()).unwrap(),
            })
            .collect();
        let entries: Vec<wgpu::BindGroupEntry> = descriptor
            .entries
            .iter()
            .zip(resources.iter())
            .map(|(entry, resource)| wgpu::BindGroupEntry {
                binding: entry.binding,
                resource: resource.clone(),
            })
            .collect();
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: descriptor.label.as_deref(),
            layout: &descriptor.layout.as_ref().0,
            entries: entries.as_slice(),
        });
        GPUBindGroup(bind_group)
    }

    #[napi]
    pub fn create_bind_group_layout(
        &self,
        descriptor: GPUBindGroupLayoutDescriptor,
    ) -> anyhow::Result<GPUBindGroupLayout> {
        let entries: Vec<wgpu::BindGroupLayoutEntry> = descriptor
            .entries
            .iter()
            .map(|entry| wgpu::BindGroupLayoutEntry::try_from(entry.clone()).unwrap())
            .collect();
        let descriptor = wgpu::BindGroupLayoutDescriptor {
            label: descriptor.label.as_deref(),
            entries: &entries,
        };
        let bind_group_layout = self.device.create_bind_group_layout(&descriptor);

        Ok(GPUBindGroupLayout(bind_group_layout))
    }

    #[napi]
    pub fn create_query_set(&self) {}

    #[napi]
    pub fn create_sampler(&self) {}

    #[napi]
    pub fn create_texture(&self, descriptor: GPUTextureDescriptor) -> anyhow::Result<GPUTexture> {
        let view_formats: Vec<wgpu::TextureFormat> = match descriptor.view_formats {
            None => vec![],
            Some(formats) => formats
                .iter()
                .map(|format| serde_plain::from_str(&format).unwrap())
                .collect(),
        };
        let descriptor = wgpu::TextureDescriptor {
            label: descriptor.label.as_deref(),
            size: match descriptor.size {
                Either::A(v) => wgpu::Extent3d {
                    width: v[0],
                    height: *v.get(1).unwrap_or(&1),
                    depth_or_array_layers: *v.get(2).unwrap_or(&1),
                },
                Either::B(o) => wgpu::Extent3d::try_from(o)?,
            },
            mip_level_count: descriptor.mip_level_count.unwrap_or(1),
            sample_count: descriptor.sample_count.unwrap_or(1),
            dimension: serde_plain::from_str(&descriptor.dimension.unwrap_or("2d".to_string()))?,
            format: serde_plain::from_str(&descriptor.format)?,
            usage: wgpu::TextureUsages::from_bits(descriptor.usage).unwrap(),
            view_formats: view_formats.as_slice(),
        };

        Ok(GPUTexture(self.device.create_texture(&descriptor)))
    }
}
