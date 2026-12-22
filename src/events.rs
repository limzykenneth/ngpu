use super::canvas::Event;
use napi_derive::napi;

#[napi(object)]
pub struct PointerEvent {
    pub pointer_id: u32,
    pub x: u32,
    pub y: u32,
    pub client_x: u32,
    pub client_y: u32,
    pub movement_x: i32,
    pub movement_y: i32,
    pub button: u32,
    pub buttons: u32,
}

impl Into<Event> for PointerEvent {
    fn into(self) -> Event {
        napi::bindgen_prelude::Either3::A(self)
    }
}

#[napi(object)]
pub struct KeyboardEvent {
    pub key: String,
    pub code: String,
    pub repeat: bool,
}

impl Into<Event> for KeyboardEvent {
    fn into(self) -> Event {
        napi::bindgen_prelude::Either3::B(self)
    }
}

#[napi(object)]
pub struct WheelEvent {
    pub delta_y: f64,
}

impl Into<Event> for WheelEvent {
    fn into(self) -> Event {
        napi::bindgen_prelude::Either3::C(self)
    }
}
