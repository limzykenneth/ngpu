use napi_derive::napi;

#[napi(js_name = "GPUTexture")]
pub struct GPUTexture(#[napi(skip)] pub wgpu::Texture);

#[napi]
impl GPUTexture {
    #[napi]
    pub fn create_view(&self) -> GPUTextureView {
        let descriptor = wgpu::TextureViewDescriptor::default();
        GPUTextureView(self.0.create_view(&descriptor))
    }
}

#[napi(js_name = "GPUTextureView")]
pub struct GPUTextureView(#[napi(skip)] pub wgpu::TextureView);
