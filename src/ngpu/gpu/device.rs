use super::{
    GPUBuffer, GPUBufferDescriptor, GPUCommandEncoder, GPUPipelineLayout,
    GPUPipelineLayoutDescriptor, GPUQueue, GPURenderPipeline, GPURenderPipelineDescriptor,
    GPUShaderModule, GPUShaderModuleDescriptor,
};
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
        let layout = descriptor.layout.as_ref().map(|layout| &layout.0);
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
            entry_point: Some(&descriptor.vertex.entry_point),
            buffers: buffers.as_slice(),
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
                entry_point: Some(&fragment.entry_point),
                targets: &fragment_targets,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            })
        } else {
            None
        };
        let multisample = wgpu::MultisampleState::default();
        let primitive = if let Some(primitive) = &descriptor.primitive {
            wgpu::PrimitiveState {
                cull_mode: None,
                front_face: wgpu::FrontFace::Ccw,
                strip_index_format: None,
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
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            }
        } else {
            wgpu::PrimitiveState::default()
        };
        let descriptor = wgpu::RenderPipelineDescriptor {
            label,
            layout,
            vertex,
            fragment,
            multisample,
            primitive,
            depth_stencil: None,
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

        Ok(GPUBuffer(self.device.create_buffer(&buffer_descriptor)))
    }
}
