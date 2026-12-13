use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;

// Pixels stored in RGBA8 with unmultiplied alpha
#[napi(object)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub data: Uint8Array,
}

// Decodes png, jpeg, webp and bmp bytes, sniffing the format from the bytes
// themselves.
#[napi]
pub fn decode_image(bytes: Uint8Array) -> anyhow::Result<DecodedImage> {
    let image = image::load_from_memory(&bytes)?.into_rgba8();
    let (width, height) = image.dimensions();
    Ok(DecodedImage {
        width,
        height,
        data: Uint8Array::new(image.into_raw()),
    })
}

// Since we don't get a mime type from a local file like we would from the server, get it from the file data
#[napi]
pub fn guess_image_mime_type(bytes: Uint8Array) -> Option<String> {
    image::guess_format(&bytes)
        .ok()
        .map(|format| format.to_mime_type().to_string())
}
