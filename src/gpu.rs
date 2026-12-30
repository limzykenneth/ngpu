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

    #[napi]
    pub fn poll_all(&self, force_wait: bool) -> bool {
        self.instance.poll_all(force_wait)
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
                depth_ops: match value.depth_load_op != None && value.depth_store_op != None {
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
                stencil_ops: match value.stencil_load_op != None && value.stencil_store_op != None {
                    false => None,
                    true => Some(wgpu::Operations {
                        load: match value.stencil_load_op.as_ref().unwrap().as_str() {
                            "clear" => wgpu::LoadOp::Clear(value.stencil_clear_value.unwrap_or(0)),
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

        let occlusion_query_set = match &descriptor.occlusion_query_set {
            None => None,
            Some(v) => Some(&v.as_ref().0),
        };

        let timestamp_writes = match &descriptor.timestamp_writes {
            None => None,
            Some(v) => Some(wgpu::RenderPassTimestampWrites::try_from(v)?),
        };

        let descriptor = wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment,
            occlusion_query_set,
            timestamp_writes,
            multiview_mask: None,
        };

        let command_encoder = self.0.as_mut().unwrap();
        let render_pass = command_encoder.begin_render_pass(&descriptor);

        Ok(GPURenderPassEncoder {
            render_pass: Some(render_pass),
        })
    }

    #[napi]
    pub fn begin_compute_pass(
        &'static mut self,
        descriptor: GPUComputePassDescriptor,
    ) -> anyhow::Result<GPUComputePassEncoder> {
        let compute_pass = self
            .0
            .as_mut()
            .unwrap()
            .begin_compute_pass(&wgpu::ComputePassDescriptor::try_from(&descriptor)?);
        Ok(GPUComputePassEncoder(Some(compute_pass)))
    }

    #[napi]
    pub fn clear_buffer(
        &mut self,
        buffer: ClassInstance<GPUBuffer>,
        offset: Option<u32>,
        size: Option<u32>,
    ) {
        let offset = offset.unwrap_or(0);
        self.0.as_mut().unwrap().clear_buffer(
            &buffer.as_ref().buffer,
            offset as u64,
            size.as_ref().map(|&s| s as u64),
        );
    }

    #[napi]
    pub fn copy_buffer_to_buffer(
        &mut self,
        source: ClassInstance<GPUBuffer>,
        source_offset: Either<ClassInstance<GPUBuffer>, u32>,
        destination: Option<Either<u32, ClassInstance<GPUBuffer>>>,
        destination_offset: Option<u32>,
        size: Option<u32>,
    ) {
        let source_buffer = &source.as_ref().buffer;
        let source_buffer_offset = match source_offset {
            Either::A(_) => 0,
            Either::B(v) => v,
        } as u64;
        let destination_buffer = &match source_offset {
            Either::A(v) => v.as_ref().buffer.clone(),
            Either::B(_) => match destination.unwrap() {
                Either::A(_) => panic!("Destination buffer not provided"),
                Either::B(v) => v.as_ref().buffer.clone(),
            },
        };
        let destination_buffer_offset = match destination_offset {
            Some(v) => v,
            None => 0,
        } as u64;
        let copy_size = size.as_ref().map(|&s| s as u64);

        self.0.as_mut().unwrap().copy_buffer_to_buffer(
            source_buffer,
            source_buffer_offset,
            destination_buffer,
            destination_buffer_offset,
            copy_size,
        );
    }

    #[napi]
    pub fn copy_buffer_to_texture(
        &mut self,
        source: GPUTexelCopyBufferInfo,
        destination: GPUTexelCopyTextureInfo,
        copy_size: GPUExtent3D,
    ) -> anyhow::Result<()> {
        let source = wgpu::TexelCopyBufferInfo::try_from(&source)?;
        let destination = wgpu::TexelCopyTextureInfo::try_from(&destination)?;
        let copy_size = wgpu::Extent3d::try_from(copy_size)?;

        self.0
            .as_mut()
            .unwrap()
            .copy_buffer_to_texture(source, destination, copy_size);

        Ok(())
    }

    #[napi]
    pub fn copy_texture_to_buffer(
        &mut self,
        source: GPUTexelCopyTextureInfo,
        destination: GPUTexelCopyBufferInfo,
        copy_size: GPUExtent3D,
    ) -> anyhow::Result<()> {
        let source = wgpu::TexelCopyTextureInfo::try_from(&source)?;
        let destination = wgpu::TexelCopyBufferInfo::try_from(&destination)?;
        let copy_size = wgpu::Extent3d::try_from(copy_size)?;

        self.0
            .as_mut()
            .unwrap()
            .copy_texture_to_buffer(source, destination, copy_size);

        Ok(())
    }

    #[napi]
    pub fn copy_texture_to_texture(
        &mut self,
        source: GPUTexelCopyTextureInfo,
        destination: GPUTexelCopyTextureInfo,
        copy_size: GPUExtent3D,
    ) -> anyhow::Result<()> {
        let source = wgpu::TexelCopyTextureInfo::try_from(&source)?;
        let destination = wgpu::TexelCopyTextureInfo::try_from(&destination)?;
        let copy_size = wgpu::Extent3d::try_from(copy_size)?;

        self.0
            .as_mut()
            .unwrap()
            .copy_texture_to_texture(source, destination, copy_size);

        Ok(())
    }

    #[napi]
    pub fn finish(&mut self) -> anyhow::Result<GPUCommandBuffer> {
        let command_buffer = self.0.take().unwrap().finish();
        Ok(GPUCommandBuffer(Some(command_buffer)))
    }

    #[napi]
    pub fn resolve_query_set(
        &mut self,
        query_set: ClassInstance<'static, GPUQuerySet>,
        first_query: u32,
        query_count: u32,
        destination: ClassInstance<'static, GPUBuffer>,
        destination_offset: u32,
    ) {
        self.0.as_mut().unwrap().resolve_query_set(
            &query_set.as_ref().0,
            std::ops::Range {
                start: first_query,
                end: first_query + query_count,
            },
            &destination.as_ref().buffer,
            destination_offset as u64,
        );
    }
}

#[napi(js_name = "GPUCommandBuffer")]
pub struct GPUCommandBuffer(Option<wgpu::CommandBuffer>);

#[napi(object, js_name = "GPURenderPassDescriptor")]
pub struct GPURenderPassDescriptor {
    pub label: Option<String>,
    pub color_attachments: Vec<GPURenderPassColorAttachment>,
    pub depth_stencil_attachment: Option<GPURenderPassDepthStencilAttachment>,
    pub timestamp_writes: Option<GPURenderPassTimestampWrite>,
    pub occlusion_query_set: Option<ClassInstance<'static, GPUQuerySet>>,
}

#[napi(js_name = "GPUQuerySet")]
pub struct GPUQuerySet(#[napi(skip)] pub wgpu::QuerySet);

#[napi(object, js_name = "GPURenderPassTimestampWrite")]
pub struct GPURenderPassTimestampWrite {
    pub query_set: ClassInstance<'static, GPUQuerySet>,
    pub beginning_of_pass_write_index: Option<u32>,
    pub end_of_pass_write_index: Option<u32>,
}

impl<'a> TryFrom<&'a GPURenderPassTimestampWrite> for wgpu::RenderPassTimestampWrites<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPURenderPassTimestampWrite) -> Result<Self, Self::Error> {
        Ok(Self {
            query_set: &value.query_set.as_ref().0,
            beginning_of_pass_write_index: value.beginning_of_pass_write_index,
            end_of_pass_write_index: value.end_of_pass_write_index,
        })
    }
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
    // TODO: Still more methods to implement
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
        let vertices = first_vertex..(first_vertex + vertex_count);
        let instances = first_instance..(first_instance + instance_count);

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
    pub fn draw_indirect(
        &mut self,
        indirect_buffer: ClassInstance<'static, GPUBuffer>,
        indirect_offset: u32,
    ) {
        self.render_pass
            .as_mut()
            .unwrap()
            .draw_indirect(&indirect_buffer.as_ref().buffer, indirect_offset as u64);
    }

    #[napi]
    pub fn draw_indexed_indirect(
        &mut self,
        indirect_buffer: ClassInstance<'static, GPUBuffer>,
        indirect_offset: u32,
    ) {
        self.render_pass
            .as_mut()
            .unwrap()
            .draw_indexed_indirect(&indirect_buffer.as_ref().buffer, indirect_offset as u64);
    }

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
    pub fn set_stencil_reference(&mut self, reference: u32) {
        self.render_pass
            .as_mut()
            .unwrap()
            .set_stencil_reference(reference);
    }

    #[napi]
    pub fn set_bind_group(
        &mut self,
        index: u32,
        bind_group: ClassInstance<GPUBindGroup>,
        dynamic_offsets: Option<napi::bindgen_prelude::Uint32Array>,
        dynamic_offsets_start: Option<u32>,
        dynamic_offsets_length: Option<u32>,
    ) {
        if let Some(render_pass) = &mut self.render_pass {
            let dynamic_offsets: &[u32] = match dynamic_offsets {
                None => &[],
                Some(v) => {
                    let dynamic_offsets_start = dynamic_offsets_start.unwrap_or(0) as usize;
                    let dynamic_offsets_end = dynamic_offsets_length
                        .unwrap_or(v.len() as u32 - dynamic_offsets_start as u32)
                        as usize;
                    &v.to_vec()[dynamic_offsets_start..dynamic_offsets_end]
                }
            };
            render_pass.set_bind_group(index, &bind_group.as_ref().0, dynamic_offsets);
        } else {
            panic!("Cannot operate when render pass not initialize");
        }
    }

    #[napi]
    pub fn dispatch_work_groups(&self) {}

    #[napi]
    pub fn end(&mut self) {
        self.render_pass.take();
    }
}

#[napi(object, js_name = "GPUTexelCopyBufferInfo")]
pub struct GPUTexelCopyBufferInfo {
    pub buffer: ClassInstance<'static, GPUBuffer>,
    pub offset: Option<u32>,
    pub bytes_per_row: Option<u32>,
    pub rows_per_image: Option<u32>,
}

impl<'a> TryFrom<&'a GPUTexelCopyBufferInfo> for wgpu::TexelCopyBufferInfo<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUTexelCopyBufferInfo) -> Result<Self, Self::Error> {
        Ok(Self {
            buffer: &value.buffer.as_ref().buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: value.offset.unwrap_or(0) as u64,
                bytes_per_row: value.bytes_per_row,
                rows_per_image: value.rows_per_image,
            },
        })
    }
}

#[napi(object, js_name = "GPUTexelCopyTextureInfo")]
pub struct GPUTexelCopyTextureInfo {
    pub aspect: Option<String>,
    pub mip_level: Option<u32>,
    pub origin: Option<Either<Vec<u32>, GPUOrigin3D>>,
    pub texture: ClassInstance<'static, GPUTexture>,
}

impl<'a> TryFrom<&'a GPUTexelCopyTextureInfo> for wgpu::TexelCopyTextureInfo<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUTexelCopyTextureInfo) -> Result<Self, Self::Error> {
        Ok(Self {
            texture: &value.texture.as_ref().0,
            mip_level: value.mip_level.unwrap_or(0),
            aspect: serde_plain::from_str(
                value.aspect.as_ref().unwrap_or(&"all".to_string()).as_str(),
            )?,
            origin: match value.origin.as_ref() {
                None => wgpu::Origin3d { x: 0, y: 0, z: 0 },
                Some(origin) => match origin {
                    Either::A(v) => wgpu::Origin3d {
                        x: *v.get(0).unwrap_or(&0),
                        y: *v.get(1).unwrap_or(&0),
                        z: *v.get(2).unwrap_or(&0),
                    },
                    Either::B(v) => wgpu::Origin3d {
                        x: v.x.unwrap_or(0),
                        y: v.y.unwrap_or(0),
                        z: v.z.unwrap_or(0),
                    },
                },
            },
        })
    }
}

#[napi(object, js_name = "GPUComputePassDescriptor")]
pub struct GPUComputePassDescriptor {
    pub label: Option<String>,
    pub timestamp_writes: Option<GPUComputePassTimestampWrites>,
}

impl<'a> TryFrom<&'a GPUComputePassDescriptor> for wgpu::ComputePassDescriptor<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUComputePassDescriptor) -> Result<Self, Self::Error> {
        Ok(Self {
            label: Some(value.label.as_deref().unwrap_or("")),
            timestamp_writes: match &value.timestamp_writes {
                None => None,
                Some(v) => Some(wgpu::ComputePassTimestampWrites::try_from(v)?),
            },
        })
    }
}

#[napi(object, js_name = "GPUComputePassTimestampWrites")]
pub struct GPUComputePassTimestampWrites {
    pub query_set: ClassInstance<'static, GPUQuerySet>,
    pub beginning_of_pass_write_index: u32,
    pub end_of_pass_write_index: u32,
}

impl<'a> TryFrom<&'a GPUComputePassTimestampWrites> for wgpu::ComputePassTimestampWrites<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUComputePassTimestampWrites) -> Result<Self, Self::Error> {
        Ok(Self {
            query_set: &value.query_set.as_ref().0,
            beginning_of_pass_write_index: Some(value.beginning_of_pass_write_index),
            end_of_pass_write_index: Some(value.end_of_pass_write_index),
        })
    }
}

#[napi]
pub struct GPUComputePassEncoder(#[napi(skip)] pub Option<wgpu::ComputePass<'static>>);

#[napi]
impl GPUComputePassEncoder {
    #[napi]
    pub fn set_pipeline(&mut self, pipeline: ClassInstance<GPUComputePipeline>) {
        self.0.as_mut().unwrap().set_pipeline(&pipeline.0);
    }

    #[napi]
    pub fn set_bind_group(
        &mut self,
        index: u32,
        bind_group: ClassInstance<GPUBindGroup>,
        dynamic_offsets: Option<napi::bindgen_prelude::Uint32Array>,
        dynamic_offsets_start: Option<u32>,
        dynamic_offsets_length: Option<u32>,
    ) {
        if let Some(compute_pass) = &mut self.0 {
            let dynamic_offsets: &[u32] = match dynamic_offsets {
                None => &[],
                Some(v) => {
                    let dynamic_offsets_start = dynamic_offsets_start.unwrap_or(0) as usize;
                    let dynamic_offsets_end = dynamic_offsets_length
                        .unwrap_or(v.len() as u32 - dynamic_offsets_start as u32)
                        as usize;
                    &v.to_vec()[dynamic_offsets_start..dynamic_offsets_end]
                }
            };
            compute_pass.set_bind_group(index, &bind_group.as_ref().0, dynamic_offsets);
        } else {
            panic!("Cannot operate when render pass not initialize");
        }
    }

    #[napi]
    pub fn dispatch_workgroups(
        &mut self,
        workgroup_count_x: u32,
        workgroup_count_y: Option<u32>,
        workgroup_count_z: Option<u32>,
    ) {
        let workgroup_count_y = workgroup_count_y.unwrap_or(1);
        let workgroup_count_z = workgroup_count_z.unwrap_or(1);
        self.0.as_mut().unwrap().dispatch_workgroups(
            workgroup_count_x,
            workgroup_count_y,
            workgroup_count_z,
        );
    }

    #[napi]
    pub fn end(&mut self) {
        self.0.take();
    }
}
