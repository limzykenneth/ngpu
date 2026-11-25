use napi_derive::napi;

#[napi(js_name = "GPUSampler")]
pub struct GPUSampler(#[napi(skip)] pub wgpu::Sampler);

impl<'a> TryFrom<&'a GPUSampler> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUSampler) -> Result<Self, Self::Error> {
        Ok(Self::Sampler(&value.0))
    }
}
