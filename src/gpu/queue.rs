use super::{GPUBuffer, GPUCommandBuffer, GPUExtent3D, GPUTexture};
use napi::{
    Either, JsValue, Unknown,
    bindgen_prelude::{ArrayBuffer, Buffer, ClassInstance, Env, FromNapiValue, PromiseRaw},
};
use napi_derive::napi;
use std::sync::Arc;

#[napi(js_name = "GPUQueue")]
pub struct GPUQueue(#[napi(skip)] pub Arc<wgpu::Queue>);

#[napi]
impl GPUQueue {
    #[napi]
    pub fn submit(&self, command_buffers: Vec<&mut GPUCommandBuffer>) {
        let command_buffers = command_buffers.into_iter().filter_map(|buf| buf.0.take());
        self.0.submit(command_buffers);
    }

    #[napi(
        ts_args_type = "buffer: GPUBuffer, bufferOffset: number, data: TypedArray | ArrayBuffer , dataOffset?: number, size?: number"
    )]
    pub fn write_buffer(
        &self,
        buffer: &GPUBuffer,
        buffer_offset: u32,
        data: Unknown<'_>,
        data_offset: Option<u32>,
        size: Option<u32>,
    ) -> anyhow::Result<()> {
        // dataOffset and size might be different units: they're normally bytes, but they count *elements* for TypedArrays
        let element_size = data
            .coerce_to_object()
            .ok()
            .and_then(|obj| obj.get::<u32>("BYTES_PER_ELEMENT").ok().flatten())
            .unwrap_or(1) as usize;

        match Buffer::from_unknown(data) {
            Ok(buf) => {
                let buf = slice_write_range(buf.as_ref(), element_size, data_offset, size);
                self.0
                    .write_buffer(&buffer.buffer, buffer_offset as u64, buf)
            }
            Err(_) => match ArrayBuffer::from_unknown(data) {
                Ok(buf) => {
                    let buf = slice_write_range(buf.as_ref(), 1, data_offset, size);
                    self.0
                        .write_buffer(&buffer.buffer, buffer_offset as u64, buf)
                }
                Err(_) => anyhow::bail!("Unsupported data type"),
            },
        };

        Ok(())
    }

    #[napi]
    pub fn write_texture(
        &self,
        destination: GPUTexelCopyTextureInfo,
        data: Unknown<'_>,
        layout: GPUTexelCopyBufferLayout,
        size: GPUExtent3D,
    ) -> anyhow::Result<()> {
        let destination = wgpu::TexelCopyTextureInfo::try_from(&destination)?;
        let size = wgpu::Extent3d::try_from(size)?;
        let layout = wgpu::TexelCopyBufferLayout::try_from(layout)?;

        match Buffer::from_unknown(data) {
            Ok(buf) => {
                let buf = buf.as_ref();
                self.0.write_texture(destination, buf, layout, size);
            }
            Err(_) => match ArrayBuffer::from_unknown(data) {
                Ok(buf) => {
                    let buf = buf.as_ref();
                    self.0.write_texture(destination, buf, layout, size);
                }
                Err(_) => anyhow::bail!("Unsupported data type"),
            },
        };

        Ok(())
    }

    #[napi]
    pub fn on_submitted_work_done<'env>(
        &self,
        env: &'env Env,
    ) -> napi::Result<PromiseRaw<'env, ()>> {
        let (tx, rx) =
            tokio::sync::oneshot::channel::<std::result::Result<(), wgpu::BufferAsyncError>>();

        let callback = move || {
            let _ = tx.send(Ok(()));
        };

        self.0.on_submitted_work_done(callback);

        Ok(env.spawn_future(async move {
            match rx.await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => Err(napi::Error::new(
                    napi::Status::GenericFailure,
                    format!("Queue submitted work done failed: {e:?}"),
                )),
                Err(_) => Err(napi::Error::new(
                    napi::Status::GenericFailure,
                    "Queue submitted work done channel closed unexpectedly",
                )),
            }
        })?)
    }
}

#[napi(object, js_name = "GPUTexelCopyTextureInfo")]
pub struct GPUTexelCopyTextureInfo {
    pub texture: ClassInstance<'static, GPUTexture>,
    pub mip_level: Option<u32>,
    pub origin: Option<Either<Vec<u32>, GPUOrigin3D>>,
    pub aspect: Option<String>,
}

impl<'a> TryFrom<&'a GPUTexelCopyTextureInfo> for wgpu::TexelCopyTextureInfo<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUTexelCopyTextureInfo) -> Result<Self, Self::Error> {
        Ok(Self {
            texture: &value.texture.as_ref().0,
            mip_level: value.mip_level.unwrap_or(0),
            aspect: serde_plain::from_str(&value.aspect.as_ref().unwrap_or(&"all".to_string()))?,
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

#[napi(object, js_name = "GPUOrigin3D")]
pub struct GPUOrigin3D {
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub z: Option<u32>,
}

#[napi(object, js_name = "GPUTexelCopyTextureInfo")]
pub struct GPUTexelCopyBufferLayout {
    pub offset: Option<u32>,
    pub bytes_per_row: Option<u32>,
    pub rows_per_image: Option<u32>,
}

impl TryFrom<GPUTexelCopyBufferLayout> for wgpu::TexelCopyBufferLayout {
    type Error = anyhow::Error;

    fn try_from(value: GPUTexelCopyBufferLayout) -> Result<Self, Self::Error> {
        Ok(Self {
            offset: value.offset.unwrap_or(0) as u64,
            bytes_per_row: value.bytes_per_row,
            rows_per_image: value.rows_per_image,
        })
    }
}

fn slice_write_range(
    bytes: &[u8],
    element_size: usize,
    data_offset: Option<u32>,
    size: Option<u32>,
) -> &[u8] {
    let start = data_offset.unwrap_or(0) as usize * element_size;
    let end = match size {
        Some(size) => start + size as usize * element_size,
        None => bytes.len(),
    };
    &bytes[start..end]
}
