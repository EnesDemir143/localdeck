//! An address as a QR code.

use crate::error::{AppError, AppResult};
use base64::prelude::{Engine as _, BASE64_STANDARD};
use qrcode::render::svg;
use qrcode::QrCode;

/// Black on white with a quiet zone, whatever the theme: cameras need the contrast.
pub fn data_url(text: &str) -> AppResult<String> {
    let code = QrCode::new(text).map_err(|err| AppError::Internal(format!("QR code: {err}")))?;
    let image = code
        .render()
        .dark_color(svg::Color("#000"))
        .light_color(svg::Color("#fff"))
        .quiet_zone(true)
        .build();
    let bytes = BASE64_STANDARD.encode(image);
    Ok(format!("data:image/svg+xml;base64,{bytes}"))
}
