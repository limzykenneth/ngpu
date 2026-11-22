use napi::bindgen_prelude::{ClassInstance, Env, JavaScriptClassExt, Reference};
use napi_derive::napi;
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    platform::pump_events::{EventLoopExtPumpEvents, PumpStatus},
    window::{Window, WindowAttributes},
};

thread_local! {
    static EVENT_LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
}

fn with_event_loop<F, R>(f: F) -> R
where
    F: FnOnce(&mut EventLoop<()>) -> R,
{
    EVENT_LOOP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let el = borrow.get_or_insert_with(|| {
            let el = EventLoop::new().expect("Failed to create winit EventLoop");
            el.set_control_flow(ControlFlow::Poll);
            el
        });
        f(el)
    })
}

#[napi(js_name = "Canvas")]
pub struct Canvas {
    window: Option<Arc<Window>>,
    pending_attrs: Option<WindowAttributes>,
    pub closed: bool,
    context: Option<Reference<Context>>,
}

#[napi]
impl Canvas {
    #[napi(constructor)]
    pub fn new() -> anyhow::Result<Canvas> {
        let window_attributes = Window::default_attributes();

        let mut canvas = Self {
            window: None,
            pending_attrs: Some(window_attributes),
            closed: false,
            context: None,
        };

        with_event_loop(|el| {
            el.pump_app_events(Some(Duration::ZERO), &mut canvas);
        });

        Ok(canvas)
    }

    #[napi]
    pub fn poll(&mut self) -> bool {
        if self.closed {
            return false;
        }

        if let Some(context) = self.context.as_mut() {
            context.present_texture();
        }

        with_event_loop(|el| {
            let status = el.pump_app_events(Some(Duration::ZERO), self);
            matches!(status, PumpStatus::Continue) && !self.closed
        })
    }

    #[napi]
    pub fn get_webgpu_context<'env>(
        &'env mut self,
        env: &Env,
        gpu: ClassInstance<GPU>,
    ) -> anyhow::Result<Reference<Context>> {
        let surface = Arc::new(
            gpu.instance
                .create_surface(self.window.as_mut().unwrap().clone())
                .unwrap(),
        );
        let context = Context::new(surface).into_reference(*env)?;
        self.context = Some(context.clone(*env)?);

        Ok(context)
    }
}

impl ApplicationHandler for Canvas {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Some(attrs) = self.pending_attrs.take() {
                let win = event_loop
                    .create_window(attrs)
                    .expect("Failed to create winit window");
                self.window = Some(Arc::new(win));
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Ensures window creation succeeds even if `resumed` already fired for an earlier Canvas
        if self.window.is_none() {
            if let Some(attrs) = self.pending_attrs.take() {
                let win = event_loop
                    .create_window(attrs)
                    .expect("Failed to create winit window");
                self.window = Some(Arc::new(win));
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(win) = &self.window else { return };
        if win.id() != window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                // state.update();
                // match state.render() {
                //     Ok(_) => {}
                //     Err(e) => {
                //         // Log the error and exit gracefully
                //         log::error!("{e}");
                //         event_loop.exit();
                //     }
                // }
                self.window.as_ref().unwrap().request_redraw();
            }
            _ => {}
        }
    }
}

#[napi(object)]
pub struct ContextConfigureOptions {
    pub device: ClassInstance<'static, GPUDevice>,
    pub format: String,
}

#[napi]
pub struct Context {
    current_texture: Option<wgpu::SurfaceTexture>,
    device: Option<Arc<ClassInstance<'static, GPUDevice>>>,
    surface: Arc<wgpu::Surface<'static>>,
}

#[napi]
impl Context {
    pub fn new(surface: Arc<wgpu::Surface<'static>>) -> Context {
        Context {
            current_texture: None,
            device: None,
            surface: surface,
        }
    }

    #[napi]
    pub fn configure(&mut self, options: ContextConfigureOptions) {
        self.device = Some(Arc::new(options.device));
        self.surface.configure(
            &self.device.clone().as_ref().unwrap().device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: serde_plain::from_str(&options.format).unwrap(),
                width: 600,
                height: 400,
                present_mode: wgpu::PresentMode::AutoNoVsync,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                desired_maximum_frame_latency: 2,
                view_formats: vec![],
                color_space: wgpu::SurfaceColorSpace::Auto,
            },
        );
    }

    #[napi]
    pub fn get_current_texture(&mut self) -> anyhow::Result<Option<GPUTexture>> {
        let (current_texture, surface_texture) = match self.surface.get_current_texture() {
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

    pub fn present_texture(&mut self) {
        if let Some(texture) = self.current_texture.take() {
            self.device.as_ref().unwrap().queue.present(texture);
        }
    }
}

#[napi(js_name = "GPU")]
pub struct GPU {
    instance: wgpu::Instance,
}

#[napi]
impl GPU {
    #[napi(constructor)]
    pub fn new() -> anyhow::Result<GPU> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            flags: Default::default(),
            memory_budget_thresholds: Default::default(),
            backend_options: Default::default(),
            display: None,
        });

        Ok(GPU { instance })
    }

    #[napi]
    pub async fn request_adapter(&self) -> anyhow::Result<GPUAdapter> {
        let adapter = self
            .instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: true,
            })
            .await
            .map(Arc::new)
            .map(GPUAdapter)?;

        Ok(adapter)
    }

    #[napi]
    pub fn get_preferred_canvas_format(&self) -> String {
        #[cfg(not(target_os = "macos"))]
        return "rgba8unorm".to_string();

        #[cfg(target_os = "macos")]
        return "bgra8unorm".to_string();
    }
}

#[napi(js_name = "GPUAdapter")]
pub struct GPUAdapter(Arc<wgpu::Adapter>);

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

#[napi(js_name = "GPUQueue")]
pub struct GPUQueue(Arc<wgpu::Queue>);

#[napi]
impl GPUQueue {
    #[napi]
    pub fn submit(&self, command_buffers: Vec<&mut GPUCommandBuffer>) {
        let command_buffers = command_buffers.into_iter().filter_map(|buf| buf.0.take());
        self.0.submit(command_buffers);
    }
}

#[napi(js_name = "GPUDevice")]
pub struct GPUDevice {
    device: wgpu::Device,
    queue: Arc<wgpu::Queue>,
}

#[napi]
impl GPUDevice {
    #[napi(getter)]
    pub fn queue(&self) -> GPUQueue {
        let queue = Arc::clone(&self.queue);
        GPUQueue(queue)
    }

    #[napi]
    pub fn create_render_pipeline(
        &self,
        descriptor: GPURenderPipelineDescriptor,
    ) -> anyhow::Result<GPURenderPipeline> {
        let label = descriptor.label.as_deref();
        let layout = descriptor.layout.as_ref().map(|layout| &layout.0);
        let vertex = wgpu::VertexState {
            module: &descriptor.vertex.module.0,
            entry_point: Some(&descriptor.vertex.entry_point),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        };
        let mut fragment_targets = vec![];
        let fragment = if let Some(fragment) = &descriptor.fragment {
            for t in &fragment.targets {
                let format: wgpu::TextureFormat = serde_plain::from_str(&t.format)?;
                let target = wgpu::ColorTargetState::from(format);
                fragment_targets.push(Some(target));
            }
            Some(wgpu::FragmentState {
                module: &fragment.module.0,
                entry_point: Some(&fragment.entry_point),
                targets: &fragment_targets,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            })
        } else {
            None
        };
        let multisample = wgpu::MultisampleState::default();
        let primitive = if let Some(primitive) = &descriptor.primitive {
            wgpu::PrimitiveState {
                cull_mode: None,
                front_face: wgpu::FrontFace::Ccw,
                strip_index_format: None,
                topology: match &primitive.topology {
                    Some(topology) => match topology.as_str() {
                        "line-list" => wgpu::PrimitiveTopology::LineList,
                        "line-strip" => wgpu::PrimitiveTopology::LineStrip,
                        "point-list" => wgpu::PrimitiveTopology::PointList,
                        "triangle-list" => wgpu::PrimitiveTopology::TriangleList,
                        "triangle-strip" => wgpu::PrimitiveTopology::TriangleStrip,
                        _ => anyhow::bail!("Invalid topology"),
                    },
                    None => wgpu::PrimitiveTopology::TriangleList,
                },
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            }
        } else {
            wgpu::PrimitiveState::default()
        };
        let descriptor = wgpu::RenderPipelineDescriptor {
            label,
            layout,
            vertex,
            fragment,
            multisample,
            primitive,
            depth_stencil: None,
            multiview_mask: None,
            cache: None,
        };

        Ok(GPURenderPipeline(
            self.device.create_render_pipeline(&descriptor),
        ))
    }

    #[napi]
    pub fn create_shader_module(&self, descriptor: GPUShaderModuleDescriptor) -> GPUShaderModule {
        let label = descriptor.label.as_deref();
        let source = wgpu::ShaderSource::Wgsl(descriptor.code.into());
        let descriptor = wgpu::ShaderModuleDescriptor { label, source };
        GPUShaderModule(self.device.create_shader_module(descriptor))
    }

    #[napi]
    pub fn create_pipeline_layout(
        &self,
        descriptor: GPUPipelineLayoutDescriptor,
    ) -> GPUPipelineLayout {
        let label = descriptor.label.as_deref();
        let descriptor = wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[],
            immediate_size: 0,
        };
        GPUPipelineLayout(self.device.create_pipeline_layout(&descriptor))
    }

    #[napi]
    pub fn create_command_encoder(&self) -> GPUCommandEncoder {
        let descriptor = wgpu::CommandEncoderDescriptor { label: None };
        let encoder = self.device.create_command_encoder(&descriptor);
        GPUCommandEncoder(Some(encoder))
    }
}

#[napi(js_name = "GPUCommandEncoder")]
pub struct GPUCommandEncoder(Option<wgpu::CommandEncoder>);

#[napi]
impl GPUCommandEncoder {
    #[napi]
    pub fn begin_render_pass(
        &'static mut self,
        descriptor: GPURenderPassDescriptor,
    ) -> anyhow::Result<GPURenderPassEncoder> {
        let mut color_attachments = vec![];
        for c in &descriptor.color_attachments {
            let clear_color = match &c.clear_value {
                Some(value) => match &value.0 {
                    napi::Either::A(c) => wgpu::Color {
                        r: c.r,
                        g: c.g,
                        b: c.b,
                        a: c.a,
                    },
                    napi::Either::B(v) => wgpu::Color {
                        r: v[0],
                        g: v[1],
                        b: v[2],
                        a: v[3],
                    },
                },
                None => wgpu::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
            };

            let load = match c.load_op.as_str() {
                "clear" => wgpu::LoadOp::Clear(clear_color),
                "load" => wgpu::LoadOp::Load,
                _ => anyhow::bail!("Invalid load operation"),
            };

            let store = match c.store_op.as_str() {
                "store" => wgpu::StoreOp::Store,
                "discard" => wgpu::StoreOp::Discard,
                _ => anyhow::bail!("Invalid store operation"),
            };

            let c = wgpu::RenderPassColorAttachment {
                view: &c.view.as_ref().0,
                resolve_target: c.resolve_target.as_ref().map(|target| &target.0),
                depth_slice: None,
                ops: wgpu::Operations { load, store },
            };
            color_attachments.push(Some(c));
        }

        let descriptor = wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        };

        let command_encoder = self.0.as_mut().unwrap();
        let render_pass = command_encoder.begin_render_pass(&descriptor);

        Ok(GPURenderPassEncoder {
            render_pass: Some(render_pass),
        })
    }

    #[napi]
    pub fn clear_buffer() {}

    #[napi]
    pub fn copy_buffer_to_buffer() {}

    #[napi]
    pub fn copy_buffer_to_texture() {}

    #[napi]
    pub fn copy_texture_to_texture() {}

    #[napi]
    pub fn copy_texture_to_buffer() {}

    #[napi]
    pub fn finish(&mut self) -> anyhow::Result<GPUCommandBuffer> {
        let command_buffer = self.0.take().unwrap().finish();
        Ok(GPUCommandBuffer(Some(command_buffer)))
    }
}

#[napi(js_name = "GPUCommandBuffer")]
pub struct GPUCommandBuffer(Option<wgpu::CommandBuffer>);

#[napi(object, js_name = "GPURenderPassDescriptor")]
pub struct GPURenderPassDescriptor {
    pub label: Option<String>,
    pub color_attachments: Vec<GPURenderPassColorAttachment>,
    // pub depth_stencil_attachment: Option<wgpu::RenderPassDepthStencilAttachment>,
    // pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites>,
    // pub occlusion_query_set: Option<wgpu::QuerySet>,
}

#[napi(object, js_name = "GPURenderPassColorAttachment")]
pub struct GPURenderPassColorAttachment {
    pub label: Option<String>,
    pub view: ClassInstance<'static, GPUTextureView>,
    pub load_op: String,
    pub store_op: String,
    pub clear_value: Option<GPUColor>,
    pub resolve_target: Option<ClassInstance<'static, GPUTextureView>>,
}

#[napi(js_name = "GPUTextureView")]
pub struct GPUTextureView(wgpu::TextureView);

#[napi(js_name = "GPUColor", transparent)]
pub struct GPUColor(napi::Either<GPUColorDict, Vec<f64>>);

#[napi(object, js_name = "GPUColorDict")]
pub struct GPUColorDict {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

#[napi(js_name = "GPURenderPassEncoder")]
pub struct GPURenderPassEncoder {
    render_pass: Option<wgpu::RenderPass<'static>>,
}

#[napi]
impl GPURenderPassEncoder {
    #[napi]
    pub fn set_pipeline(&mut self, pipeline: &GPURenderPipeline) {
        let render_pass = self.render_pass.as_mut().unwrap();
        render_pass.set_pipeline(&pipeline.0);
    }

    #[napi]
    pub fn draw(
        &mut self,
        vertex_count: u32,
        instance_count: Option<u32>,
        first_vertex: Option<u32>,
        first_instance: Option<u32>,
    ) {
        let first_vertex = first_vertex.unwrap_or(0);
        let first_instance = first_instance.unwrap_or(0);
        let instance_count = instance_count.unwrap_or(1);
        let vertices = first_vertex..vertex_count;
        let instances = first_instance..instance_count;

        let render_pass = self.render_pass.as_mut().unwrap();
        render_pass.draw(vertices, instances);
    }

    #[napi]
    pub fn draw_indexed() {}

    #[napi]
    pub fn draw_indirect() {}

    #[napi]
    pub fn draw_indexed_indirect() {}

    #[napi]
    pub fn set_index_buffer() {}

    #[napi]
    pub fn set_vertex_buffer() {}

    #[napi]
    pub fn set_stencil_reference() {}

    #[napi]
    pub fn set_bind_group() {}

    #[napi]
    pub fn dispatch_work_groups() {}

    #[napi]
    pub fn end(&mut self) {
        self.render_pass.take();
    }
}

#[napi(js_name = "GPUPipelineLayout")]
pub struct GPUPipelineLayout(wgpu::PipelineLayout);

#[napi(object, js_name = "GPURenderPipelineDescriptor")]
pub struct GPURenderPipelineDescriptor {
    pub label: Option<String>,
    pub layout: Option<ClassInstance<'static, GPUPipelineLayout>>,
    pub vertex: GPUVertexState,
    pub fragment: Option<GPUFragmentState>,
    pub primitive: Option<GPUPrimitiveState>,
}

#[napi(object, js_name = "GPUPrimitiveState")]
pub struct GPUPrimitiveState {
    pub topology: Option<String>,
}

#[napi(object, js_name = "GPUVertexState")]
pub struct GPUVertexState {
    pub module: ClassInstance<'static, GPUShaderModule>,
    pub entry_point: String,
}

#[napi(object, js_name = "GPUFragmentState")]
pub struct GPUFragmentState {
    pub module: ClassInstance<'static, GPUShaderModule>,
    pub entry_point: String,
    pub targets: Vec<GPUColorTargetState>,
}

#[napi(object, js_name = "GPUColorTargetState")]
pub struct GPUColorTargetState {
    pub format: String,
}

#[napi(js_name = "GPUShaderModule")]
pub struct GPUShaderModule(wgpu::ShaderModule);

#[napi(js_name = "GPURenderPipeline")]
pub struct GPURenderPipeline(wgpu::RenderPipeline);

#[napi(object, js_name = "GPUShaderModuleDescriptor")]
pub struct GPUShaderModuleDescriptor {
    pub code: String,
    pub label: Option<String>,
}

#[napi(object, js_name = "GPUPipelineLayoutDescriptor")]
pub struct GPUPipelineLayoutDescriptor {
    pub bind_group_layouts: Vec<ClassInstance<'static, GPUShaderModule>>,
    pub label: Option<String>,
}

#[napi(js_name = "GPUTexture")]
pub struct GPUTexture(wgpu::Texture);

#[napi]
impl GPUTexture {
    #[napi]
    pub fn create_view(&self) -> GPUTextureView {
        let descriptor = wgpu::TextureViewDescriptor::default();
        GPUTextureView(self.0.create_view(&descriptor))
    }
}
