pub mod events;
pub mod gpu;
pub mod image;

use events::*;
use gpu::{GPU, device::GPUDevice, texture::GPUTexture};
use napi::bindgen_prelude::{
    ClassInstance, Either3, Env, FunctionRef, JavaScriptClassExt, Reference,
};
use napi_derive::napi;
use std::{cell::RefCell, collections::HashMap, sync::Arc, time::Duration};

use winit::{
    application::ApplicationHandler,
    dpi::LogicalPosition,
    event::{
        ElementState, MouseButton,
        MouseScrollDelta::{LineDelta, PixelDelta},
        WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, PhysicalKey},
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

#[napi(object)]
pub struct CanvasDimension {
    pub width: u32,
    pub height: u32,
}

type Event = Either3<PointerEvent, KeyboardEvent, WheelEvent>;

#[napi(js_name = "Canvas")]
pub struct Canvas {
    window: Option<Arc<Window>>,
    pending_attrs: Option<WindowAttributes>,
    pub closed: bool,
    context: Option<Reference<Context>>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    cursor_position: Option<LogicalPosition<u32>>,
    previous_cursor_position: Option<LogicalPosition<u32>>,
    // Version of the browser MouseEvent buttons prop https://developer.mozilla.org/en-US/docs/Web/API/MouseEvent/buttons
    mouse_button_status: u32,
    event_handlers: HashMap<String, Vec<FunctionRef<Event, ()>>>,
    current_env: Option<Env>,
}

#[napi]
impl Canvas {
    #[napi(constructor)]
    pub fn new(dimension: Option<CanvasDimension>) -> anyhow::Result<Canvas> {
        let mut window_attributes = Window::default_attributes();
        if let Some(d) = dimension {
            window_attributes =
                window_attributes.with_inner_size(winit::dpi::LogicalSize::new(d.width, d.height))
        }

        let mut canvas = Self {
            window: None,
            pending_attrs: Some(window_attributes),
            closed: false,
            context: None,
            width: None,
            height: None,
            cursor_position: None,
            previous_cursor_position: None,
            mouse_button_status: 0,
            event_handlers: HashMap::new(),
            current_env: None,
        };

        with_event_loop(|el| {
            el.pump_app_events(Some(Duration::ZERO), &mut canvas);
        });

        Ok(canvas)
    }

    #[napi]
    pub fn poll(&mut self, env: Env) -> bool {
        if self.closed {
            return false;
        }

        if let Some(context) = self.context.as_mut() {
            context.present_texture();
        }

        with_event_loop(|el| {
            self.current_env = Some(env);
            let status = el.pump_app_events(Some(Duration::ZERO), self);
            self.current_env = None;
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
        let context = Context::new(surface, self.width.unwrap(), self.height.unwrap())
            .into_reference(*env)?;
        self.context = Some(context.clone(*env)?);

        Ok(context)
    }

    #[napi]
    pub fn add_event_listener(&mut self, event_type: String, callback: FunctionRef<Event, ()>) {
        // self.click_callbacks.push(callback);
        match self.event_handlers.get(&event_type) {
            None => {
                self.event_handlers.insert(event_type.clone(), vec![]);
            }
            _ => (),
        };

        let handlers = self.event_handlers.get_mut(&event_type).unwrap();
        handlers.push(callback);
    }
}

impl ApplicationHandler for Canvas {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Some(attrs) = self.pending_attrs.take() {
                let win = event_loop
                    .create_window(attrs)
                    .expect("Failed to create winit window");
                let logical_size = win.inner_size().to_logical(win.scale_factor());
                self.width = Some(logical_size.width);
                self.height = Some(logical_size.height);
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
        let Some(env) = &self.current_env else {
            return;
        };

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
            WindowEvent::CursorMoved {
                device_id: _,
                position,
            } => {
                let logical_position: LogicalPosition<u32> =
                    position.to_logical(win.scale_factor());
                self.previous_cursor_position = self.cursor_position.take();
                self.cursor_position = Some(logical_position);

                // Handle move
                match self.event_handlers.get("mousemove") {
                    None => (),
                    Some(handlers) => {
                        for func_ref in handlers {
                            if let Ok(func) = func_ref.borrow_back(env) {
                                let _ = func.call(Either3::A(PointerEvent {
                                    pointer_id: 1,
                                    x: logical_position.x,
                                    y: logical_position.y,
                                    client_x: logical_position.x,
                                    client_y: logical_position.y,
                                    movement_x: match self.previous_cursor_position {
                                        None => 0,
                                        Some(pos) => logical_position.x as i32 - pos.x as i32,
                                    },
                                    movement_y: match self.previous_cursor_position {
                                        None => 0,
                                        Some(pos) => logical_position.y as i32 - pos.y as i32,
                                    },
                                    buttons: self.mouse_button_status,
                                    button: 0,
                                }));
                            }
                        }
                    }
                };

                match self.event_handlers.get("pointermove") {
                    None => (),
                    Some(handlers) => {
                        for func_ref in handlers {
                            if let Ok(func) = func_ref.borrow_back(env) {
                                let _ = func.call(
                                    PointerEvent {
                                        pointer_id: 1,
                                        x: logical_position.x,
                                        y: logical_position.y,
                                        client_x: logical_position.x,
                                        client_y: logical_position.y,
                                        movement_x: match self.previous_cursor_position {
                                            None => 0,
                                            Some(pos) => logical_position.x as i32 - pos.x as i32,
                                        },
                                        movement_y: match self.previous_cursor_position {
                                            None => 0,
                                            Some(pos) => logical_position.y as i32 - pos.y as i32,
                                        },
                                        buttons: self.mouse_button_status,
                                        button: 0,
                                    }
                                    .into(),
                                );
                            }
                        }
                    }
                };
            }
            WindowEvent::MouseWheel {
                device_id: _,
                delta,
                phase: _,
            } => {
                match self.event_handlers.get("wheel") {
                    None => (),
                    Some(handlers) => {
                        for func_ref in handlers {
                            if let Ok(func) = func_ref.borrow_back(env) {
                                let _ = func.call(
                                    WheelEvent {
                                        delta_y: match delta {
                                            LineDelta(_wx, wy) => wy as f64 * 120.0,
                                            PixelDelta(p) => p.to_logical(win.scale_factor()).y,
                                        },
                                    }
                                    .into(),
                                );
                            }
                        }
                    }
                };
            }
            WindowEvent::MouseInput {
                device_id: _,
                state,
                button,
            } => {
                // Skip this event as it is a weird state
                if self.cursor_position == None {
                    return;
                };

                let button_index = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => 2,
                    MouseButton::Middle => 4,
                    MouseButton::Back => 8,
                    MouseButton::Forward => 16,
                    _ => 0,
                };

                let button_id = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Back => 3,
                    MouseButton::Forward => 4,
                    _ => 0,
                };

                match state {
                    ElementState::Pressed => {
                        self.mouse_button_status |= button_index;

                        // Handle pressed
                        match self.event_handlers.get("mousedown") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            PointerEvent {
                                                pointer_id: 1,
                                                x: self.cursor_position.unwrap().x,
                                                y: self.cursor_position.unwrap().y,
                                                client_x: self.cursor_position.unwrap().x,
                                                client_y: self.cursor_position.unwrap().y,
                                                movement_x: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().x as i32
                                                            - pos.x as i32
                                                    }
                                                },
                                                movement_y: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().y as i32
                                                            - pos.y as i32
                                                    }
                                                },
                                                buttons: self.mouse_button_status,
                                                button: button_id,
                                            }
                                            .into(),
                                        );
                                    }
                                }
                            }
                        };

                        match self.event_handlers.get("pointerdown") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            PointerEvent {
                                                pointer_id: 1,
                                                x: self.cursor_position.unwrap().x,
                                                y: self.cursor_position.unwrap().y,
                                                client_x: self.cursor_position.unwrap().x,
                                                client_y: self.cursor_position.unwrap().y,
                                                movement_x: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().x as i32
                                                            - pos.x as i32
                                                    }
                                                },
                                                movement_y: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().y as i32
                                                            - pos.y as i32
                                                    }
                                                },
                                                buttons: self.mouse_button_status,
                                                button: button_id,
                                            }
                                            .into(),
                                        );
                                    }
                                }
                            }
                        };
                    }
                    ElementState::Released => {
                        self.mouse_button_status &= !button_index;

                        // Handle click
                        match self.event_handlers.get("click") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            PointerEvent {
                                                pointer_id: 1,
                                                x: self.cursor_position.unwrap().x,
                                                y: self.cursor_position.unwrap().y,
                                                client_x: self.cursor_position.unwrap().x,
                                                client_y: self.cursor_position.unwrap().y,
                                                movement_x: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().x as i32
                                                            - pos.x as i32
                                                    }
                                                },
                                                movement_y: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().y as i32
                                                            - pos.y as i32
                                                    }
                                                },
                                                buttons: self.mouse_button_status,
                                                button: button_id,
                                            }
                                            .into(),
                                        );
                                    }
                                }
                            }
                        };

                        // Handle release
                        match self.event_handlers.get("mouseup") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            PointerEvent {
                                                pointer_id: 1,
                                                x: self.cursor_position.unwrap().x,
                                                y: self.cursor_position.unwrap().y,
                                                client_x: self.cursor_position.unwrap().x,
                                                client_y: self.cursor_position.unwrap().y,
                                                movement_x: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().x as i32
                                                            - pos.x as i32
                                                    }
                                                },
                                                movement_y: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().y as i32
                                                            - pos.y as i32
                                                    }
                                                },
                                                buttons: self.mouse_button_status,
                                                button: button_id,
                                            }
                                            .into(),
                                        );
                                    }
                                }
                            }
                        };

                        match self.event_handlers.get("pointerup") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            PointerEvent {
                                                pointer_id: 1,
                                                x: self.cursor_position.unwrap().x,
                                                y: self.cursor_position.unwrap().y,
                                                client_x: self.cursor_position.unwrap().x,
                                                client_y: self.cursor_position.unwrap().y,
                                                movement_x: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().x as i32
                                                            - pos.x as i32
                                                    }
                                                },
                                                movement_y: match self.previous_cursor_position {
                                                    None => 0,
                                                    Some(pos) => {
                                                        self.cursor_position.unwrap().y as i32
                                                            - pos.y as i32
                                                    }
                                                },
                                                buttons: self.mouse_button_status,
                                                button: button_id,
                                            }
                                            .into(),
                                        );
                                    }
                                }
                            }
                        };
                    }
                };
            }
            WindowEvent::KeyboardInput {
                device_id: _,
                event,
                is_synthetic: _,
            } => {
                let code = match event.physical_key {
                    PhysicalKey::Code(c) => serde_plain::to_string(&c).unwrap(),
                    _ => return,
                }
                .to_string();
                let key = match event.logical_key {
                    Key::Named(k) => serde_plain::to_string(&k).unwrap(),
                    Key::Character(c) => c.to_string(),
                    _ => return,
                };
                let repeat = event.repeat;
                let state = &event.state;

                // Keyboard released
                match state {
                    ElementState::Released => {
                        // Handle key released
                        match self.event_handlers.get("keyup") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            KeyboardEvent {
                                                key: key.clone(),
                                                code: code.clone(),
                                                repeat,
                                            }
                                            .into(),
                                        );
                                    };
                                }
                            }
                        };
                    }
                    ElementState::Pressed => {
                        // Handle key released
                        match self.event_handlers.get("keydown") {
                            None => (),
                            Some(handlers) => {
                                for func_ref in handlers {
                                    if let Ok(func) = func_ref.borrow_back(env) {
                                        let _ = func.call(
                                            KeyboardEvent {
                                                key: key.clone(),
                                                code: code.clone(),
                                                repeat,
                                            }
                                            .into(),
                                        );
                                    };
                                }
                            }
                        };
                    }
                };
            }
            _ => {}
        }
    }
}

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
    surface: Arc<wgpu::Surface<'static>>,
    width: u32,
    height: u32,
}

#[napi]
impl Context {
    pub fn new(surface: Arc<wgpu::Surface<'static>>, width: u32, height: u32) -> Context {
        Context {
            current_texture: None,
            device: None,
            surface: surface,
            width,
            height,
        }
    }

    #[napi]
    pub fn configure(&mut self, options: ContextConfigureOptions) -> anyhow::Result<()> {
        self.device = Some(Arc::new(options.device));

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

        self.surface.configure(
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

        Ok(())
    }

    #[napi]
    pub fn get_current_texture(&mut self) -> anyhow::Result<Option<GPUTexture>> {
        // NOTE: not sure this is the correct way to deal with this
        if let Some(surface) = &self.current_texture {
            return Ok(Some(GPUTexture(surface.texture.clone())));
        };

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

    pub fn get_configuration(&self) {
        // TODO
    }

    pub fn present_texture(&mut self) {
        if let Some(texture) = self.current_texture.take() {
            self.device.as_ref().unwrap().queue.present(texture);
        }
    }
}
