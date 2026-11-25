use napi_derive::napi;

#[napi(js_name = "GPUTexture")]
pub struct GPUTexture(#[napi(skip)] pub wgpu::Texture);

// NOTE: Lifetime not long enough
// impl<'a> TryFrom<&'a GPUTexture> for wgpu::BindingResource<'a> {
//     type Error = anyhow::Error;
//
//     fn try_from(value: &'a GPUTexture) -> Result<Self, Self::Error> {
//         let texture_view = value.create_view();
//         Ok(Self::TextureView(&texture_view.0))
//     }
// }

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

impl<'a> TryFrom<&'a GPUTextureView> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUTextureView) -> Result<Self, Self::Error> {
        Ok(Self::TextureView(&value.0))
    }
}

#[napi(js_name = "GPUExternalTexture")]
pub struct GPUExternalTexture(#[napi(skip)] pub wgpu::ExternalTexture);

impl<'a> TryFrom<&'a GPUExternalTexture> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUExternalTexture) -> Result<Self, Self::Error> {
        Ok(Self::ExternalTexture(&value.0))
    }
}
