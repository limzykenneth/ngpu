use napi_derive::napi;

#[napi(js_name = "GPUColor", transparent)]
pub struct GPUColor(pub napi::Either<GPUColorDict, Vec<f64>>);

#[napi(object, js_name = "GPUColorDict")]
pub struct GPUColorDict {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

#[napi(object, js_name = "GPUColorTargetState")]
pub struct GPUColorTargetState {
    pub format: String,
    pub blend: Option<GPUBlendState>,
}

#[napi(object, js_name = "GPUBlendComponent")]
pub struct GPUBlendComponent {
    pub operation: Option<String>,
    pub src_factor: Option<String>,
    pub dst_factor: Option<String>,
}

#[napi(object, js_name = "GPUBlendState")]
pub struct GPUBlendState {
    pub color: GPUBlendComponent,
    pub alpha: GPUBlendComponent,
}

impl TryFrom<&GPUBlendComponent> for wgpu::BlendComponent {
    type Error = anyhow::Error;

    fn try_from(value: &GPUBlendComponent) -> Result<Self, Self::Error> {
        // Defaults per the WebGPU spec: operation "add", srcFactor "one", dstFactor "zero"
        Ok(wgpu::BlendComponent {
            operation: match &value.operation {
                Some(o) => serde_plain::from_str(o)?,
                None => wgpu::BlendOperation::Add,
            },
            src_factor: match &value.src_factor {
                Some(f) => serde_plain::from_str(f)?,
                None => wgpu::BlendFactor::One,
            },
            dst_factor: match &value.dst_factor {
                Some(f) => serde_plain::from_str(f)?,
                None => wgpu::BlendFactor::Zero,
            },
        })
    }
}

impl TryFrom<&GPUColorTargetState> for wgpu::ColorTargetState {
    type Error = anyhow::Error;

    fn try_from(value: &GPUColorTargetState) -> Result<Self, Self::Error> {
        let format: wgpu::TextureFormat = serde_plain::from_str(&value.format)?;
        let mut target = wgpu::ColorTargetState::from(format);
        if let Some(blend) = &value.blend {
            target.blend = Some(wgpu::BlendState {
                color: (&blend.color).try_into()?,
                alpha: (&blend.alpha).try_into()?,
            });
        }
        Ok(target)
    }
}
