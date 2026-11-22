use napi_derive::napi;

#[napi(js_name = "GPUColor", transparent)]
pub struct GPUColor(pub napi::Either<GPUColorDict, Vec<f64>>);

#[napi(object, js_name = "GPUColorDict")]
pub struct GPUColorDict {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

#[napi(object, js_name = "GPUColorTargetState")]
pub struct GPUColorTargetState {
    pub format: String,
}
