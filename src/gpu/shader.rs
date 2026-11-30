use napi_derive::napi;

#[napi(js_name = "GPUShaderModule")]
pub struct GPUShaderModule(#[napi(skip)] pub wgpu::ShaderModule);

#[napi(object, js_name = "GPUShaderModuleDescriptor")]
pub struct GPUShaderModuleDescriptor {
    pub code: String,
    pub label: Option<String>,
}
