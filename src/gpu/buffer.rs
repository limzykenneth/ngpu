use napi::bindgen_prelude::{ArrayBuffer, ClassInstance, Env, PromiseRaw};
use napi_derive::napi;
use std::num::NonZero;
use std::ops::Bound;

#[napi(js_name = "GPUBuffer")]
pub struct GPUBuffer {
    #[napi(skip)]
    pub buffer: wgpu::Buffer,
}

#[napi]
impl GPUBuffer {
    #[napi(getter)]
    pub fn label(&self) {
        // TODO
    }

    #[napi(getter)]
    pub fn map_state(&self) {
        // TODO
    }

    #[napi(getter)]
    pub fn size(&self) {
        // TODO
    }

    #[napi(getter)]
    pub fn usage(&self) {
        // TODO
    }

    #[napi]
    pub fn get_mapped_range(
        &self,
        env: Env,
        offset: Option<u32>,
        size: Option<u32>,
    ) -> anyhow::Result<ArrayBuffer<'_>> {
        let offset = offset.unwrap_or(0);
        let bounds = match size {
            Some(s) => (
                Bound::Included(offset as u64),
                Bound::Excluded(offset as u64 + s as u64),
            ),
            None => (Bound::Included(offset as u64), Bound::Unbounded),
        };

        let mut buffer_view = self.buffer.get_mapped_range_mut(bounds)?;
        let ptr = buffer_view.slice(..).as_raw_ptr().as_ptr() as *mut u8;
        let len = buffer_view.len();
        let ab = unsafe { ArrayBuffer::from_external(&env, ptr, len, (), |_, _| {})? };

        Ok(ab)
    }

    #[napi]
    pub fn unmap(&self) {
        self.buffer.unmap();
    }

    #[napi]
    pub fn destroy(&self) {
        self.buffer.destroy();
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn map_async<'env>(
        &self,
        env: &'env Env,
        mode: u32,
        offset: Option<u32>,
        size: Option<u32>,
    ) -> napi::Result<PromiseRaw<'env, ()>> {
        let map_mode = match mode {
            1 => wgpu::MapMode::Read,
            2 => wgpu::MapMode::Write,
            _ => panic!("Unsupported map mode"),
        };
        let offset = offset.unwrap_or(0);
        let bounds = match size {
            Some(s) => (
                Bound::Included(offset as u64),
                Bound::Excluded(offset as u64 + s as u64),
            ),
            None => (Bound::Included(offset as u64), Bound::Unbounded),
        };

        let (tx, rx) =
            tokio::sync::oneshot::channel::<std::result::Result<(), wgpu::BufferAsyncError>>();

        let callback = move |res| {
            let _ = tx.send(res);
        };

        self.buffer.map_async(map_mode, bounds, callback);

        Ok(env.spawn_future(async move {
            match rx.await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => Err(napi::Error::new(
                    napi::Status::GenericFailure,
                    format!("Buffer mapAsync failed: {e:?}"),
                )),
                Err(_) => Err(napi::Error::new(
                    napi::Status::GenericFailure,
                    "Buffer mapAsync channel closed unexpectedly",
                )),
            }
        })?)
    }
}

impl<'a> TryFrom<&'a GPUBuffer> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUBuffer) -> Result<Self, Self::Error> {
        Ok(Self::Buffer(wgpu::BufferBinding {
            buffer: &value.buffer,
            offset: 0,
            size: None,
        }))
    }
}

#[napi(js_name = "GPUBufferView")]
pub struct GPUBufferView(#[napi(skip)] pub wgpu::BufferView);

#[napi(object, js_name = "GPUBufferDescriptor")]
pub struct GPUBufferDescriptor {
    pub label: Option<String>,
    pub mapped_at_creation: Option<bool>,
    pub size: f64,
    pub usage: u32,
}

#[napi(object, js_name = "GPUBufferBinding")]
pub struct GPUBufferBinding<'a> {
    pub buffer: ClassInstance<'a, GPUBuffer>,
    pub offset: Option<u32>,
    pub size: Option<u32>,
}

impl<'a> TryFrom<&'a GPUBufferBinding<'a>> for wgpu::BindingResource<'a> {
    type Error = anyhow::Error;

    fn try_from(value: &'a GPUBufferBinding) -> Result<Self, Self::Error> {
        Ok(Self::Buffer(wgpu::BufferBinding {
            buffer: &value.buffer.as_ref().buffer,
            offset: value.offset.unwrap_or(0) as u64,
            size: match value.size {
                Some(v) => NonZero::new(v as u64),
                None => None,
            },
        }))
    }
}
