use super::{GPUBindGroupLayout, GPUColorTargetState, GPUShaderModule};
use napi::bindgen_prelude::{ClassInstance, Either};
use napi_derive::napi;
use std::collections::HashMap;

#[napi(js_name = "GPURenderPipeline")]
pub struct GPURenderPipeline(#[napi(skip)] pub wgpu::RenderPipeline);

#[napi]
impl GPURenderPipeline {
    #[napi]
    pub fn get_bind_group_layout(&self, index: u32) -> GPUBindGroupLayout {
        let layout = self.0.get_bind_group_layout(index);
        GPUBindGroupLayout(layout)
    }
}

#[napi(object, js_name = "GPURenderPipelineDescriptor")]
pub struct GPURenderPipelineDescriptor {
    pub label: Option<String>,
    // TODO: This probably should not be optional
    pub layout: Option<Either<ClassInstance<'static, GPUPipelineLayout>, String>>,
    pub vertex: GPUVertexState,
    pub fragment: Option<GPUFragmentState>,
    pub primitive: Option<GPUPrimitiveState>,
    pub depth_stencil: Option<GPUDepthStencilState>,
    pub multisample: Option<GPUMultisampleState>,
}

#[napi(js_name = "GPUPipelineLayout")]
pub struct GPUPipelineLayout(#[napi(skip)] pub wgpu::PipelineLayout);

#[napi(object, js_name = "GPUPipelineLayoutDescriptor")]
pub struct GPUPipelineLayoutDescriptor {
    pub bind_group_layouts: Vec<ClassInstance<'static, GPUBindGroupLayout>>,
    pub label: Option<String>,
}

#[napi(object, js_name = "GPUPrimitiveState")]
pub struct GPUPrimitiveState {
    pub topology: Option<String>,
    pub cull_mode: Option<String>,
    pub strip_index_format: Option<String>,
    pub front_face: Option<String>,
    pub unclipped_depth: Option<bool>,
}

#[napi(object, js_name = "GPUVertexState")]
pub struct GPUVertexState {
    pub module: ClassInstance<'static, GPUShaderModule>,
    pub entry_point: Option<String>,
    pub buffers: Option<Vec<GPUVertexBufferLayout>>,
    pub constants: Option<HashMap<String, f64>>,
}

#[derive(Clone)]
#[napi(object)]
pub struct GPUVertexBufferLayout {
    pub array_stride: u32,
    pub attributes: Vec<GPUVertexAttribute>,
    pub step_mode: Option<String>,
}

#[derive(Clone)]
#[napi(object)]
pub struct GPUVertexAttribute {
    pub format: String,
    pub offset: u32,
    pub shader_location: u32,
}

#[napi(object, js_name = "GPUFragmentState")]
pub struct GPUFragmentState {
    pub module: ClassInstance<'static, GPUShaderModule>,
    pub entry_point: Option<String>,
    pub targets: Vec<GPUColorTargetState>,
}

#[napi(object, js_name = "GPUDepthStencilState")]
pub struct GPUDepthStencilState {
    pub depth_bias: Option<i32>,
    pub depth_bias_clamp: Option<f64>,
    pub depth_bias_slope_scale: Option<f64>,
    pub depth_compare: Option<String>,
    pub depth_write_enabled: Option<bool>,
    pub format: String,
    pub stencil_back: Option<GPUStencilFaceState>,
    pub stencil_front: Option<GPUStencilFaceState>,
    pub stencil_read_mask: Option<u32>,
    pub stencil_write_mask: Option<u32>,
}

impl TryFrom<GPUDepthStencilState> for wgpu::DepthStencilState {
    type Error = anyhow::Error;

    fn try_from(value: GPUDepthStencilState) -> Result<Self, Self::Error> {
        let stencil_front = value
            .stencil_front
            .unwrap_or(GPUStencilFaceState::default());
        let stencil_back = value.stencil_back.unwrap_or(GPUStencilFaceState::default());

        Ok(Self {
            format: serde_plain::from_str(&value.format)?,
            depth_write_enabled: value.depth_write_enabled,
            depth_compare: serde_plain::from_str(
                &value.depth_compare.unwrap_or("always".to_string()),
            )?,
            stencil: wgpu::StencilState {
                front: wgpu::StencilFaceState::try_from(stencil_front)?,
                back: wgpu::StencilFaceState::try_from(stencil_back)?,
                read_mask: value.stencil_read_mask.unwrap_or(0xFFFFFFFF),
                write_mask: value.stencil_write_mask.unwrap_or(0xFFFFFFFF),
            },
            bias: wgpu::DepthBiasState {
                constant: value.depth_bias.unwrap_or(0),
                slope_scale: value.depth_bias_slope_scale.unwrap_or(0.0) as f32,
                clamp: value.depth_bias_clamp.unwrap_or(0.0) as f32,
            },
        })
    }
}

#[derive(Default)]
#[napi(object, js_name = "GPUDepthStencilState")]
pub struct GPUStencilFaceState {
    pub compare: Option<String>,
    pub fail_op: Option<String>,
    pub depth_fail_op: Option<String>,
    pub pass_op: Option<String>,
}

impl TryFrom<GPUStencilFaceState> for wgpu::StencilFaceState {
    type Error = anyhow::Error;

    fn try_from(value: GPUStencilFaceState) -> Result<Self, Self::Error> {
        Ok(Self {
            compare: serde_plain::from_str(&value.compare.unwrap_or("always".to_string()))?,
            depth_fail_op: serde_plain::from_str(
                &value.depth_fail_op.unwrap_or("keep".to_string()),
            )?,
            fail_op: serde_plain::from_str(&value.fail_op.unwrap_or("keep".to_string()))?,
            pass_op: serde_plain::from_str(&value.pass_op.unwrap_or("keep".to_string()))?,
        })
    }
}

#[napi(object, js_name = "GPUMultisampleState")]
pub struct GPUMultisampleState {
    pub alpha_to_coverage_enabled: Option<bool>,
    pub count: Option<u32>,
    pub mask: Option<u32>,
}

impl TryFrom<GPUMultisampleState> for wgpu::MultisampleState {
    type Error = anyhow::Error;

    fn try_from(value: GPUMultisampleState) -> Result<Self, Self::Error> {
        Ok(Self {
            count: value.count.unwrap_or(1),
            mask: value.mask.unwrap_or(0xFFFFFFFF) as u64,
            alpha_to_coverage_enabled: value.alpha_to_coverage_enabled.unwrap_or(false),
        })
    }
}
