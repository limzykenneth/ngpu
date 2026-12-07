use super::GPUDevice;
use napi_derive::napi;
use std::{collections::HashSet, sync::Arc};

#[napi(js_name = "GPUAdapter")]
pub struct GPUAdapter(#[napi(skip)] pub Arc<wgpu::Adapter>);

#[napi]
impl GPUAdapter {
    #[napi(getter)]
    pub fn features(&self) -> anyhow::Result<HashSet<String>> {
        let features = self
            .0
            .features()
            .features_webgpu
            .iter_names()
            .map(|(name, _)| name.to_ascii_lowercase().replace('_', "-"))
            .collect();

        Ok(features)
    }

    #[napi(getter)]
    pub fn info(&self) {
        // TODO
    }

    #[napi(getter)]
    pub fn limits(&self) {
        // TODO
    }

    #[napi]
    pub async fn request_device(
        &self,
        descriptor: Option<GPUDeviceDescriptor>,
    ) -> anyhow::Result<GPUDevice> {
        let label = match &descriptor {
            None => None,
            Some(d) => d.label.as_deref(),
        };

        let required_features = match &descriptor {
            None => wgpu::Features::empty(),
            Some(d) => match &d.required_features {
                None => wgpu::Features::empty(),
                Some(features) => {
                    let joined = features
                        .iter()
                        .map(|f| f.to_ascii_uppercase().replace('-', "_"))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    let webgpu_flags: wgpu::Features = if joined.is_empty() {
                        wgpu::Features::empty()
                    } else {
                        serde_plain::from_str(&joined)?
                    };
                    webgpu_flags
                }
            },
        };

        let (device, queue) = self
            .0
            .request_device(&wgpu::DeviceDescriptor {
                label,
                required_features,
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

#[napi(object, js_name = "GPUDeviceDescriptor")]
pub struct GPUDeviceDescriptor {
    // TODO
    // pub default_queue: Option<>,
    pub label: Option<String>,
    pub required_features: Option<Vec<String>>,
    // pub required_limits: Option<>,
}
