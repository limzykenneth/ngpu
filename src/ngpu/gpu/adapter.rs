use super::GPUDevice;
use napi_derive::napi;
use std::sync::Arc;

#[napi(js_name = "GPUAdapter")]
pub struct GPUAdapter(#[napi(skip)] pub Arc<wgpu::Adapter>);

#[napi]
impl GPUAdapter {
    #[napi]
    pub async fn request_device(&self) -> anyhow::Result<GPUDevice> {
        let (device, queue) = self
            .0
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            })
            .await?;

        Ok(GPUDevice {
            device,
            queue: Arc::new(queue),
        })
    }
}
