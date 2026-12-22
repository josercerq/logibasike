//! Keyboard diagnostics over the USB cable. The Flatpak ships it as `basike-probe`.
//!
//! - no argument: lists the HID interfaces and dumps the onboard blocks. Read-only.
//! - `tela <ms>`: uploads colour bars, pausing `<ms>` after each packet. The keyboard
//!   shows an upload percentage that stays at 00% at the normal pace; this tells
//!   whether pacing is the reason. Replaces the picture on the keyboard's screen.
//!
//! `0x84` (lighting) is confirmed. `0x83` (key map) and `0x85` (macros) are the
//! read commands the protocol suggests; this shows whether the firmware answers.

use std::time::{Duration, Instant};

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{
    BasikeKeyboard, Command, KeyboardLink, Packet, ProtocolError, REPORT_ID, REPORT_SIZE,
    SCREEN_HEIGHT, SCREEN_WIDTH, Transport, encode_rgb565_be,
};

fn dump(
    transport: &mut HidapiTransport,
    cmd: Command,
    len: u16,
    name: &str,
) -> Result<(), ProtocolError> {
    println!("=== {name} (cmd=0x{:02x}) ===", cmd as u8);
    transport.send_feature_report(Packet::build_query(cmd, 0x00, len).as_bytes())?;
    std::thread::sleep(Duration::from_millis(70));
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = REPORT_ID;
    let received = transport.get_feature_report(&mut buf)?;
    for (row, bytes) in buf[..received].chunks(16).enumerate() {
        println!("  {:03x}: {bytes:02x?}", row * 16);
    }
    Ok(())
}

fn upload_bars(transport: HidapiTransport, pause: Duration) -> Result<(), ProtocolError> {
    let colors: [[u8; 3]; 5] = [
        [255, 0, 0],
        [255, 255, 0],
        [0, 255, 0],
        [0, 255, 255],
        [0, 0, 255],
    ];
    let bar = SCREEN_WIDTH / colors.len();
    let pixels: Vec<u8> = (0..SCREEN_WIDTH * SCREEN_HEIGHT)
        .flat_map(|pixel| colors[(pixel % SCREEN_WIDTH) / bar])
        .collect();
    let frame = encode_rgb565_be(SCREEN_WIDTH, SCREEN_HEIGHT, &pixels, 3)?;
    let connection = transport.connection;
    let started = Instant::now();
    BasikeKeyboard::new(transport, connection).send_screen_frame_paced(&frame, pause)?;
    println!(
        "uploaded with {} ms between packets in {:.1} s",
        pause.as_millis(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pause = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => None,
        ["tela", ms] => Some(Duration::from_millis(ms.parse()?)),
        _ => return Err("usage: basike-probe [tela <ms>]".into()),
    };
    for (path, product, page, usage) in HidapiTransport::list_interfaces()? {
        println!("{path}: 258a:{product:04x} usage {page:04x}/{usage:04x}");
    }
    let mut transport = HidapiTransport::open_first()?;
    println!("Opened via {:?}", transport.connection);
    if transport.connection != KeyboardLink::Wired {
        return Err("connect the USB cable first".into());
    }
    if let Some(pause) = pause {
        return Ok(upload_bars(transport, pause)?);
    }
    for (cmd, len, name) in [
        (Command::GetLed, 0x80, "lighting"),
        (Command::GetKeymap, 0x200, "key map"),
        (Command::GetMacro, 0x200, "macros"),
    ] {
        if let Err(error) = dump(&mut transport, cmd, len, name) {
            println!("  {error}");
        }
    }
    Ok(())
}
