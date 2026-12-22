use super::{Context, GPU, events::*};
use image::codecs::{bmp::BmpEncoder, jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder};
use image::{ColorType, ImageEncoder};
use napi::bindgen_prelude::{
    Buffer, ClassInstance, Either3, Env, FunctionRef, JavaScriptClassExt, PromiseRaw, Reference,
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

pub type Event = Either3<PointerEvent, KeyboardEvent, WheelEvent>;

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

#[napi]
pub struct OffscreenCanvas {
    context: Option<Reference<Context>>,
    pub width: u32,
    pub height: u32,
}

#[napi]
impl OffscreenCanvas {
    #[napi(constructor)]
    pub fn new(dimension: Option<CanvasDimension>) -> anyhow::Result<OffscreenCanvas> {
        // let mut window_attributes = Window::default_attributes();
        let mut width = 100;
        let mut height = 100;
        if let Some(d) = dimension {
            width = d.width;
            height = d.height;
        };

        let canvas = Self {
            context: None,
            width,
            height,
        };

        Ok(canvas)
    }

    #[napi]
    pub fn get_webgpu_context<'env>(
        &'env mut self,
        env: &Env,
    ) -> anyhow::Result<Reference<Context>> {
        let context = Context::new_offscreen(self.width, self.height).into_reference(*env)?;
        self.context = Some(context.clone(*env)?);
        Ok(context)
    }

    #[napi(ts_return_type = "Promise<Buffer>")]
    pub fn convert_to_blob<'env>(
        &self,
        env: &'env Env,
        options: Option<ConvertToBlobOptions>,
    ) -> napi::Result<PromiseRaw<'env, Buffer>> {
        let context = self.context.as_ref().unwrap().clone(*env).unwrap();
        let texture = context.texture.as_ref().unwrap().clone();
        let device = context.device.as_ref().unwrap().clone();
        let queue = device.queue.clone();
        let device = device.device.clone();

        env.spawn_future(async move {
            let (w, h) = (texture.width(), texture.height());
            let bpp = texture.format().block_copy_size(None).unwrap_or(4);
            let unpadded = w * bpp;
            let padded = unpadded.div_ceil(256) * 256;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (padded * h) as u64,
                mapped_at_creation: false,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            });
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(h),
                    },
                },
                texture.size(),
            );

            queue.submit(Some(encoder.finish()));

            let (tx, rx) = tokio::sync::oneshot::channel();
            let slice = buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            tokio::task::spawn_blocking(move || {
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            })
            .await
            .map_err(|e| napi::Error::from_reason(e.to_string()))?;

            rx.await
                .map_err(|_| napi::Error::from_reason("map_async dropped"))?
                .map_err(|e| napi::Error::from_reason(format!("{e:?}")))?;

            let mapped = slice
                .get_mapped_range()
                .map_err(|e| napi::Error::from_reason(e.to_string()))?;
            let mut pixels = Vec::with_capacity((unpadded * h) as usize);
            for row in mapped.chunks_exact(padded as usize) {
                pixels.extend_from_slice(&row[..unpadded as usize]);
            }

            drop(mapped);
            buffer.unmap();

            let mut image_bytes = Vec::new();
            let options = options.unwrap_or(ConvertToBlobOptions {
                image_type: "image/png".to_string(),
                quality: 1.0,
            });

            match options.image_type.as_str() {
                "image/jpeg" => {
                    JpegEncoder::new_with_quality(
                        &mut image_bytes,
                        (options.quality * 100.0) as u8,
                    )
                    .write_image(&pixels, w, h, ColorType::Rgba8.into())
                    .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                }
                "image/webp" => {
                    // NOTE: image-rs only support lossless WebP,
                    //       quality options will be ignore
                    WebPEncoder::new_lossless(&mut image_bytes)
                        .write_image(&pixels, w, h, ColorType::Rgba8.into())
                        .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                }
                "image/bmp" => {
                    BmpEncoder::new(&mut image_bytes)
                        .write_image(&pixels, w, h, ColorType::Rgba8.into())
                        .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                }
                "image/png" => {
                    PngEncoder::new(&mut image_bytes)
                        .write_image(&pixels, w, h, ColorType::Rgba8.into())
                        .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                }
                _ => {
                    PngEncoder::new(&mut image_bytes)
                        .write_image(&pixels, w, h, ColorType::Rgba8.into())
                        .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                }
            };

            Ok(Buffer::from(image_bytes))
        })
    }
}

#[napi(object)]
pub struct ConvertToBlobOptions {
    #[napi(js_name = "type")]
    pub image_type: String,
    pub quality: f64,
}
