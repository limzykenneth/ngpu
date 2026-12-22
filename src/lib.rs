pub mod canvas;
pub mod events;
pub mod gpu;

use gpu::{GPU, device::GPUDevice, texture::GPUTexture};
use napi::bindgen_prelude::ClassInstance;
use napi_derive::napi;
use std::sync::Arc;

#[napi(object)]
pub struct ContextConfigureOptions {
    pub alpha_mode: Option<String>,
    pub color_space: Option<String>,
    pub device: ClassInstance<'static, GPUDevice>,
    pub format: String,
    pub tone_mapping: Option<ContextToneMappingOptions>,
    pub usage: Option<u32>,
    pub view_formats: Option<Vec<String>>,
}

#[napi(object)]
pub struct ContextToneMappingOptions {
    pub mode: Option<String>,
}

#[napi]
pub struct Context {
    current_texture: Option<wgpu::SurfaceTexture>,
    device: Option<Arc<ClassInstance<'static, GPUDevice>>>,
    surface: Option<Arc<wgpu::Surface<'static>>>,
    width: u32,
    height: u32,
    texture: Option<wgpu::Texture>,
    format: Option<wgpu::TextureFormat>,
    usage: Option<wgpu::TextureUsages>,
}

#[napi]
impl Context {
    pub fn new(surface: Arc<wgpu::Surface<'static>>, width: u32, height: u32) -> Context {
        Context {
            current_texture: None,
            device: None,
            surface: Some(surface),
            width,
            height,
            texture: None,
            format: None,
            usage: None,
        }
    }

    pub fn new_offscreen(width: u32, height: u32) -> Context {
        Context {
            current_texture: None,
            device: None,
            surface: None,
            width,
            height,
            texture: None,
            format: None,
            usage: None,
        }
    }

    #[napi]
    pub fn configure(&mut self, options: ContextConfigureOptions) -> anyhow::Result<()> {
        self.device = Some(Arc::new(options.device));
        self.format = serde_plain::from_str(options.format.as_str())?;
        self.usage = Some(
            options
                .usage
                .and_then(wgpu::TextureUsages::from_bits)
                .unwrap_or(wgpu::TextureUsages::RENDER_ATTACHMENT),
        );

        let alpha_mode = match options.alpha_mode {
            Some(mode) => serde_plain::from_str(&mode)?,
            None => wgpu::CompositeAlphaMode::Opaque,
        };
        let color_space = match options.color_space {
            Some(space) => serde_plain::from_str(&space)?,
            None => wgpu::SurfaceColorSpace::Auto,
        };
        let view_formats: Vec<wgpu::TextureFormat> = match options.view_formats {
            None => vec![],
            Some(formats) => formats
                .iter()
                .map(|f| serde_plain::from_str(&f).unwrap())
                .collect(),
        };

        if let Some(surface) = self.surface.as_ref() {
            // Windowed canvas
            surface.configure(
                &self.device.clone().as_ref().unwrap().device,
                &wgpu::SurfaceConfiguration {
                    usage: options
                        .usage
                        .and_then(wgpu::TextureUsages::from_bits)
                        .unwrap_or(wgpu::TextureUsages::RENDER_ATTACHMENT),
                    format: serde_plain::from_str(&options.format).unwrap(),
                    width: self.width,
                    height: self.height,
                    present_mode: wgpu::PresentMode::AutoNoVsync,
                    // Not every surface supports premultiplied alpha, which is what p5
                    // uses because transparent canvases in the browser ONLY work with that.
                    // I'm passing it through here because p5's code will pick the right
                    // default for node, but heads up! Not all values work!!
                    alpha_mode,
                    desired_maximum_frame_latency: 2,
                    view_formats,
                    color_space,
                },
            );
        } else {
            // Offscreen canvas
            self.texture = Some(self.device.as_ref().unwrap().clone().device.create_texture(
                &wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                    // TODO: review
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.format.unwrap(),
                    usage: self.usage.unwrap(),
                    view_formats: &[],
                },
            ));
        };

        Ok(())
    }

    #[napi]
    pub fn get_current_texture(&mut self) -> anyhow::Result<Option<GPUTexture>> {
        // NOTE: not sure this is the correct way to deal with this
        if let Some(surface) = &self.current_texture {
            return Ok(Some(GPUTexture(surface.texture.clone())));
        } else if let Some(texture) = &self.texture {
            // Offscreen canvas
            return Ok(Some(GPUTexture(texture.clone())));
        };

        let (current_texture, surface_texture) =
            match self.surface.as_ref().unwrap().get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(surface_texture) => {
                    (GPUTexture(surface_texture.texture.clone()), surface_texture)
                }
                wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => {
                    (GPUTexture(surface_texture.texture.clone()), surface_texture)
                }
                wgpu::CurrentSurfaceTexture::Timeout
                | wgpu::CurrentSurfaceTexture::Occluded
                | wgpu::CurrentSurfaceTexture::Validation => {
                    // Skip this frame
                    return Ok(None);
                }
                wgpu::CurrentSurfaceTexture::Outdated => {
                    // NEXT: Save config during configure and reuse here if needed
                    // self.surface.configure(
                    //     &self.device.unwrap().as_ref().device,
                    //     &wgpu::SurfaceConfiguration {
                    //         usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    //         format: surface_format,
                    //         width: 600,
                    //         height: 400,
                    //         present_mode: surface_caps.present_modes[0],
                    //         alpha_mode: surface_caps.alpha_modes[0],
                    //         desired_maximum_frame_latency: 2,
                    //         view_formats: vec![],
                    //         color_space: wgpu::SurfaceColorSpace::Auto,
                    //     },
                    // );
                    return Ok(None);
                }
                wgpu::CurrentSurfaceTexture::Lost => {
                    // You could recreate the devices and all resources
                    // created with it here, but we'll just bail
                    anyhow::bail!("Lost device");
                }
            };

        self.current_texture = Some(surface_texture);

        Ok(Some(current_texture))
    }

    pub fn get_configuration(&self) {
        // TODO
    }

    pub fn present_texture(&mut self) {
        if let Some(texture) = self.current_texture.take() {
            self.device.as_ref().unwrap().queue.present(texture);
        }
    }
}
