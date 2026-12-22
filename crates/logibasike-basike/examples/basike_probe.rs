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
    BasikeKeyboard, Command, HEADER_SIZE, KeyboardLink, Packet, ProtocolError, REPORT_ID,
    REPORT_SIZE, SCREEN_HEIGHT, SCREEN_WIDTH, Transport, encode_rgb565_be,
};

fn dump(transport: &mut HidapiTransport, query: &Packet, name: &str) -> Result<(), ProtocolError> {
    let sent = &query.as_bytes()[..HEADER_SIZE];
    println!("=== {name}: {sent:02x?} ===");
    transport.send_feature_report(query.as_bytes())?;
    std::thread::sleep(Duration::from_millis(70));
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = REPORT_ID;
    let received = transport.get_feature_report(&mut buf)?;
    for (row, bytes) in buf[..received].chunks(16).enumerate() {
        println!("  {:03x}: {bytes:02x?}", row * 16);
    }
    Ok(())
}

/// Asks for a 512-byte block in 128-byte pages. The whole block comes back as a
/// bare 8-byte header, as if the firmware kept only the low byte of the 520-byte
/// length. Where the page number goes is unknown, so both header bytes are tried.
fn page_queries(cmd: Command) -> Result<Vec<Packet>, ProtocolError> {
    const PAGE: u16 = 0x80;
    let header = |total, index| {
        let mut packet = Packet::build(cmd, 0x00, total, index, &[])?;
        packet.set_len(PAGE);
        Ok(packet)
    };
    (0..4)
        .map(|page| header(4, page))
        .chain((0..4).map(|page| header(page, 0)))
        .collect()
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
    let mut queries = vec![(Packet::build_query(Command::GetLed, 0x00, 0x80), "lighting")];
    for (cmd, name) in [
        (Command::GetKeymap, "key map"),
        (Command::GetMacro, "macros"),
    ] {
        queries.extend(page_queries(cmd)?.into_iter().map(|query| (query, name)));
    }
    for (query, name) in queries {
        if let Err(error) = dump(&mut transport, &query, name) {
            println!("  {error}");
        }
    }
    Ok(())
}
