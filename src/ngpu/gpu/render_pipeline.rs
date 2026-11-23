use super::{GPUColorTargetState, GPUShaderModule};
use napi::bindgen_prelude::ClassInstance;
use napi_derive::napi;

#[napi(js_name = "GPURenderPipeline")]
pub struct GPURenderPipeline(#[napi(skip)] pub wgpu::RenderPipeline);

#[napi(object, js_name = "GPURenderPipelineDescriptor")]
pub struct GPURenderPipelineDescriptor {
    pub label: Option<String>,
    pub layout: Option<ClassInstance<'static, GPUPipelineLayout>>,
    pub vertex: GPUVertexState,
    pub fragment: Option<GPUFragmentState>,
    pub primitive: Option<GPUPrimitiveState>,
}

#[napi(js_name = "GPUPipelineLayout")]
pub struct GPUPipelineLayout(#[napi(skip)] pub wgpu::PipelineLayout);

#[napi(object, js_name = "GPUPipelineLayoutDescriptor")]
pub struct GPUPipelineLayoutDescriptor {
    pub bind_group_layouts: Vec<ClassInstance<'static, GPUShaderModule>>,
    pub label: Option<String>,
}

#[napi(object, js_name = "GPUPrimitiveState")]
pub struct GPUPrimitiveState {
    pub topology: Option<String>,
}

#[napi(object, js_name = "GPUVertexState")]
pub struct GPUVertexState {
    pub module: ClassInstance<'static, GPUShaderModule>,
    pub entry_point: String,
    pub buffers: Option<Vec<GPUVertexBufferLayout>>,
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
    pub entry_point: String,
    pub targets: Vec<GPUColorTargetState>,
}
