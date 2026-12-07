use napi::Either;
use napi_derive::napi;

#[napi(js_name = "GPUTexture")]
pub struct GPUTexture(#[napi(skip)] pub wgpu::Texture);

#[napi]
impl GPUTexture {
    #[napi(getter)]
    pub fn depth_or_array_layers(&self) -> u32 {
        self.0.depth_or_array_layers()
    }

    #[napi(getter)]
    pub fn dimension(&self) -> anyhow::Result<String> {
        Ok(serde_plain::to_string(&self.0.dimension())?)
    }

    #[napi(getter)]
    pub fn format(&self) -> anyhow::Result<String> {
        Ok(serde_plain::to_string(&self.0.format())?)
    }

    #[napi(getter)]
    pub fn height(&self) -> u32 {
        self.0.height()
    }

    #[napi(getter)]
    pub fn label(&self) -> String {
        // wgpu has no direct access to label string
        "".to_string()
    }

    #[napi(getter)]
    pub fn mip_level_count(&self) -> u32 {
        self.0.mip_level_count()
    }

    #[napi(getter)]
    pub fn sample_count(&self) -> u32 {
        self.0.sample_count()
    }

    #[napi(getter)]
    pub fn usage(&self) -> u32 {
        self.0.usage().bits()
    }

    #[napi(getter)]
    pub fn width(&self) -> u32 {
        self.0.width()
    }

    #[napi]
    pub fn create_view(&self) -> GPUTextureView {
        let descriptor = wgpu::TextureViewDescriptor::default();
        GPUTextureView(self.0.create_view(&descriptor))
    }

    #[napi]
    pub fn destroy(&mut self) {
        self.0.destroy();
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

#[napi(object, js_name = "GPUBufferBinding")]
pub struct GPUTextureDescriptor {
    pub dimension: Option<String>,
    pub format: String,
    pub label: Option<String>,
    pub mip_level_count: Option<u32>,
    pub sample_count: Option<u32>,
    pub size: Either<Vec<u32>, GPUExtent3D>,
    pub usage: u32,
    pub view_formats: Option<Vec<String>>,
}

#[napi(object, js_name = "GPUExtent3D")]
pub struct GPUExtent3D {
    pub width: u32,
    pub height: Option<u32>,
    pub depth_or_array_layers: Option<u32>,
}

impl TryFrom<GPUExtent3D> for wgpu::Extent3d {
    type Error = anyhow::Error;

    fn try_from(value: GPUExtent3D) -> Result<Self, Self::Error> {
        Ok(Self {
            width: value.width,
            height: value.height.unwrap_or(1),
            depth_or_array_layers: value.depth_or_array_layers.unwrap_or(1),
        })
    }
}

// impl<'a> TryFrom<GPUTextureDescriptor> for wgpu::TextureDescriptor<'a> {
//     type Error = anyhow::Error;
//
//     fn try_from(value: GPUTextureDescriptor) -> Result<Self, Self::Error> {
//         Ok(Self {
//             label: value.label.as_deref(),
//             // size:
//             mip_level_count: value.mip_level_count.unwrap_or(1),
//             sample_count: value.sample_count.unwrap_or(1),
//             dimension: serde_plain::from_str(&value.dimension.unwrap_or("2d".to_string()))?,
//             format: serde_plain::from_str(&value.format)?,
//             usage: wgpu::TextureUsages::from_bits(value.usage).unwrap(),
//             view_formats:
//         })
//     }
// }
