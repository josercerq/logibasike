//! Operações que bloqueiam: rode sempre fora da thread da interface.

use std::path::Path;

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{
    BasikeKeyboard, KeyboardLink, LedConfig, ProtocolError, Rgb, SCREEN_HEIGHT, SCREEN_WIDTH,
    encode_rgb565_be,
};

use super::{BasikeMacro, Keymap};

fn open() -> Result<BasikeKeyboard<HidapiTransport>, ProtocolError> {
    let transport = HidapiTransport::open_first()?;
    let connection = transport.connection;
    Ok(BasikeKeyboard::new(transport, connection))
}

/// Abre o teclado (cabo 258a:019d ou dongle 258a:0150) só para saber como está ligado.
pub fn detect() -> Result<KeyboardLink, ProtocolError> {
    Ok(open()?.connection())
}

pub fn write_led(led: &LedConfig) -> Result<(), ProtocolError> {
    open()?.set_led(led)
}

pub fn show_live_color(color: Rgb) -> Result<(), ProtocolError> {
    open()?.set_live_solid_color(color)
}

pub fn write_keymap(keymap: &Keymap) -> Result<(), ProtocolError> {
    open()?.set_keymap(keymap)
}

pub fn write_macro(entry: &BasikeMacro) -> Result<(), ProtocolError> {
    open()?.set_macro(&entry.name, &entry.events)
}

/// Sincroniza a hora local do computador e devolve o que foi enviado.
pub fn sync_clock() -> Result<String, ProtocolError> {
    let unreadable = || ProtocolError::Io("não foi possível ler a data do sistema".to_string());
    let output = std::process::Command::new("date")
        .arg("+%Y %m %d %H %M %S %w")
        .output()
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (year, rest) = text.trim().split_once(' ').ok_or_else(unreadable)?;
    let year: u16 = year.parse().map_err(|_| unreadable())?;
    let fields: Vec<u8> = rest
        .split(' ')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| unreadable())?;
    let [month, day, hour, minute, second, weekday] = fields[..] else {
        return Err(unreadable());
    };
    open()?.sync_screen_clock(year, month, day, hour, minute, second, weekday)?;
    Ok(format!(
        "{day:02}/{month:02}/{year} {hour:02}:{minute:02}:{second:02}"
    ))
}

/// Converte a imagem para 240×135 e envia para a telinha.
pub fn upload_image(path: &Path) -> Result<(), ProtocolError> {
    let frame = load_frame(path)?;
    open()?.send_screen_frame(&frame)
}

/// O formato vem do conteúdo, não da extensão: o portal de arquivos não garante o nome.
fn load_frame(path: &Path) -> Result<Vec<u8>, ProtocolError> {
    let invalid = |e: String| ProtocolError::Io(format!("erro ao abrir imagem: {e}"));
    let decoded = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|e| invalid(e.to_string()))?
        .decode()
        .map_err(|e| invalid(e.to_string()))?;
    let fitted = decoded
        .resize_to_fill(240, 135, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    encode_rgb565_be(SCREEN_WIDTH, SCREEN_HEIGHT, fitted.as_raw(), 3)
}

/// Envia um gradiente de teste para validar a telinha.
pub fn upload_test_gradient() -> Result<(), ProtocolError> {
    let gradient = image::RgbImage::from_fn(240, 135, |x, y| {
        let ramp = |value: u32, max: u32| u8::try_from(value * 255 / max).unwrap_or(u8::MAX);
        image::Rgb([ramp(x, 239), ramp(y, 134), ramp(239 - x, 239)])
    });
    let frame = encode_rgb565_be(SCREEN_WIDTH, SCREEN_HEIGHT, gradient.as_raw(), 3)?;
    open()?.send_screen_frame(&frame)
}

#[cfg(test)]
mod tests {
    use logibasike_basike::SCREEN_FRAME_BYTES;

    use super::*;

    #[test]
    fn any_image_becomes_one_full_frame_whatever_its_extension() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("sem-extensao");
        image::RgbImage::from_pixel(37, 90, image::Rgb([255, 0, 0]))
            .save_with_format(&path, image::ImageFormat::Png)
            .expect("write image");
        let frame = load_frame(&path).expect("frame");
        assert_eq!(frame.len(), SCREEN_FRAME_BYTES);
        assert_eq!(frame[..2], [0xf8, 0x00]);
    }

    #[test]
    fn a_file_that_is_not_an_image_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("foto.png");
        std::fs::write(&path, "texto").expect("write file");
        load_frame(&path).expect_err("not an image");
    }
}
