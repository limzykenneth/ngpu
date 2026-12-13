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

fn to_byte(v: f32) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

#[napi]
pub fn resize_image(
    src: Uint8Array,
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
) -> anyhow::Result<Uint8Array> {
    if src.len() != (sw * sh * 4) as usize {
        anyhow::bail!("Pixel data doesn't match the input size");
    }
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return Ok(Uint8Array::new(vec![0; (dw * dh * 4) as usize]));
    }

    // Premultiply alpha to give to imageops
    let mut premultiplied = Vec::with_capacity(src.len());
    for px in src.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        premultiplied.extend([
            px[0] as f32 / 255.0 * a,
            px[1] as f32 / 255.0 * a,
            px[2] as f32 / 255.0 * a,
            a,
        ]);
    }
    let image = image::Rgba32FImage::from_raw(sw, sh, premultiplied)
        .ok_or_else(|| anyhow::anyhow!("Pixel data doesn't match the given size"))?;
    let resized = image::imageops::resize(&image, dw, dh, image::imageops::FilterType::Triangle);

    // Convert back to unmultiplied alpha for p5
    let mut out = Vec::with_capacity((dw * dh * 4) as usize);
    for px in resized.as_raw().chunks_exact(4) {
        let a = px[3];
        for c in &px[..3] {
            out.push(if a > 0.0 { to_byte(c / a) } else { 0 });
        }
        out.push(to_byte(a));
    }
    Ok(Uint8Array::new(out))
}
