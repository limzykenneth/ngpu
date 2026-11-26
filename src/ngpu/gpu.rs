pub mod adapter;
pub mod bind_group;
pub mod buffer;
pub mod color;
pub mod device;
pub mod queue;
pub mod render_pipeline;
pub mod sampler;
pub mod shader;
pub mod texture;

use adapter::*;
use bind_group::*;
use buffer::*;
use color::*;
use device::*;
use napi::{Either, bindgen_prelude::ClassInstance};
use napi_derive::napi;
use queue::*;
use render_pipeline::*;
use sampler::*;
use shader::*;
use std::sync::Arc;
use texture::*;

#[napi(js_name = "GPU")]
pub struct GPU {
    #[napi(skip)]
    pub instance: wgpu::Instance,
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

        let depth_stencil_attachment = match &descriptor.depth_stencil_attachment {
            None => None,
            Some(value) => Some(wgpu::RenderPassDepthStencilAttachment {
                view: match value.view {
                    Either::A(ref v) => &v.as_ref().create_view().0,
                    Either::B(ref v) => &v.as_ref().0,
                },
                depth_ops: match (value.depth_load_op != None && value.depth_store_op != None) {
                    false => None,
                    true => Some(wgpu::Operations {
                        load: match value.depth_load_op.as_ref().unwrap().as_str() {
                            "clear" => wgpu::LoadOp::Clear(value.depth_clear_value.unwrap() as f32),
                            "load" => wgpu::LoadOp::Load,
                            _ => anyhow::bail!("Invalid depth load operation"),
                        },
                        store: match value.depth_store_op.as_ref().unwrap().as_str() {
                            "store" => wgpu::StoreOp::Store,
                            "discard" => wgpu::StoreOp::Discard,
                            _ => anyhow::bail!("Invalid depth store operation"),
                        },
                    }),
                },
                stencil_ops: match (value.stencil_load_op != None && value.stencil_store_op != None)
                {
                    false => None,
                    true => Some(wgpu::Operations {
                        load: match value.stencil_load_op.as_ref().unwrap().as_str() {
                            "clear" => wgpu::LoadOp::Clear(value.stencil_clear_value.unwrap()),
                            "load" => wgpu::LoadOp::Load,
                            _ => anyhow::bail!("Invalid depth load operation"),
                        },
                        store: match value.stencil_store_op.as_ref().unwrap().as_str() {
                            "store" => wgpu::StoreOp::Store,
                            "discard" => wgpu::StoreOp::Discard,
                            _ => anyhow::bail!("Invalid depth store operation"),
                        },
                    }),
                },
            }),
        };

        let descriptor = wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: depth_stencil_attachment,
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
    // TODO: NEXT
    pub depth_stencil_attachment: Option<GPURenderPassDepthStencilAttachment>,
    // pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites>,
    // pub occlusion_query_set: Option<wgpu::QuerySet>,
}

#[napi(object, js_name = "GPURenderPassDepthStencilAttachment")]
pub struct GPURenderPassDepthStencilAttachment {
    pub depth_clear_value: Option<f64>,
    pub depth_load_op: Option<String>,
    // NOTE: these read only flags are not used
    pub depth_read_only: Option<bool>,
    pub depth_store_op: Option<String>,
    pub stencil_clear_value: Option<u32>,
    pub stencil_load_op: Option<String>,
    // NOTE: these read only flags are not used
    pub stencil_read_only: Option<bool>,
    pub stencil_store_op: Option<String>,
    pub view: Either<ClassInstance<'static, GPUTexture>, ClassInstance<'static, GPUTextureView>>,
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
    pub fn draw_indexed(
        &mut self,
        index_count: u32,
        instance_count: Option<u32>,
        first_index: Option<u32>,
        base_vertex: Option<i32>,
        first_instance: Option<u32>,
    ) {
        let instance_count = instance_count.unwrap_or(1);
        let first_index = first_index.unwrap_or(0);
        let base_vertex = base_vertex.unwrap_or(0);
        let first_instance = first_instance.unwrap_or(0);
        self.render_pass.as_mut().unwrap().draw_indexed(
            first_index..(first_index + index_count),
            base_vertex,
            first_instance..(first_instance + instance_count),
        );
    }

    #[napi]
    pub fn draw_indirect() {}

    #[napi]
    pub fn draw_indexed_indirect() {}

    #[napi]
    pub fn set_index_buffer(&mut self, buffer: &GPUBuffer, index_format: String) {
        self.render_pass.as_mut().unwrap().set_index_buffer(
            buffer.buffer.slice(..),
            match index_format.as_str() {
                "uint16" => wgpu::IndexFormat::Uint16,
                "uint32" => wgpu::IndexFormat::Uint32,
                _ => panic!("Invalid index format"),
            },
        );
    }

    #[napi]
    pub fn set_vertex_buffer(
        &mut self,
        slot: u32,
        buffer: &GPUBuffer,
        // NOTE: Not sure if it is a problem function don't take all options
        _offset: Option<u32>,
        _size: Option<u32>,
    ) {
        self.render_pass
            .as_mut()
            .unwrap()
            .set_vertex_buffer(slot, buffer.buffer.slice(..));
    }

    #[napi]
    pub fn set_stencil_reference() {}

    #[napi]
    pub fn set_bind_group(
        &mut self,
        index: u32,
        bind_group: ClassInstance<GPUBindGroup>,
        dynamic_offsets: Option<u32>,
        dynamic_offsets_length: Option<u32>,
    ) {
        if let Some(render_pass) = &mut self.render_pass {
            render_pass.set_bind_group(index, &bind_group.as_ref().0, &[]);
        } else {
            panic!("Cannot operate when render pass not initialize");
        }
    }

    #[napi]
    pub fn dispatch_work_groups() {}

    #[napi]
    pub fn end(&mut self) {
        self.render_pass.take();
    }
}
