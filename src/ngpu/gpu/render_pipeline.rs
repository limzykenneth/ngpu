use super::{GPUBindGroupLayout, GPUColorTargetState, GPUShaderModule};
use napi::bindgen_prelude::{ClassInstance, Either};
use napi_derive::napi;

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
    // TODO: incomplete and a bit inaccurate
    pub label: Option<String>,
    pub layout: Option<Either<ClassInstance<'static, GPUPipelineLayout>, String>>,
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
    // NOTE: more fields that needs implementation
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
