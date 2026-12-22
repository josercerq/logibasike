//! Keyboard diagnostics over the USB cable. The Flatpak ships it as `basike-probe`.
//!
//! Lists the HID interfaces and dumps the onboard blocks. Read-only.
//!
//! `0x84` (lighting) reads whole. `0x83` (key map) and `0x85` (macros) answer
//! with at most 247 of their 512 bytes. In the key map, header byte 2 picks what
//! comes back (`0` the keys, `1` the FN layer, `0x80` the FN layer from byte 120),
//! so this tries every value, looking for the rest of the keys.

use std::time::Duration;

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{
    Command, HEADER_SIZE, KeyboardLink, Packet, ProtocolError, REPORT_ID, REPORT_SIZE, Transport,
};

/// The longest answer the firmware gives: it keeps the low byte of the length,
/// which counts the 8-byte header.
const LONGEST: u16 = 0xff - 8;

fn read(transport: &mut HidapiTransport, query: &Packet) -> Result<Vec<u8>, ProtocolError> {
    transport.send_feature_report(query.as_bytes())?;
    std::thread::sleep(Duration::from_millis(70));
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = REPORT_ID;
    let received = transport.get_feature_report(&mut buf)?;
    Ok(buf[..received].to_vec())
}

fn print(name: &str, answer: Result<&[u8], &ProtocolError>) {
    println!("=== {name} ===");
    match answer {
        Ok(bytes) => {
            for (row, bytes) in bytes.chunks(16).enumerate() {
                println!("  {:03x}: {bytes:02x?}", row * 16);
            }
        }
        Err(error) => println!("  {error}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (path, product, page, usage) in HidapiTransport::list_interfaces()? {
        println!("{path}: 258a:{product:04x} usage {page:04x}/{usage:04x}");
    }
    let mut transport = HidapiTransport::open_first()?;
    println!("Opened via {:?}", transport.connection);
    if transport.connection != KeyboardLink::Wired {
        return Err("connect the USB cable first".into());
    }
    for (name, cmd, len) in [
        ("lighting", Command::GetLed, 0x80),
        ("macros", Command::GetMacro, LONGEST),
    ] {
        let answer = read(&mut transport, &Packet::build_query(cmd, 0, len));
        print(name, answer.as_deref());
    }

    // The answer repeats the header it was asked with, so only the data tells
    // two answers apart.
    let mut seen: Vec<(u8, Vec<u8>)> = Vec::new();
    for sub_cmd in 0..=u8::MAX {
        let name = format!("key map {sub_cmd:02x}");
        let query = Packet::build_query(Command::GetKeymap, sub_cmd, LONGEST);
        // A read can time out once and work the next time.
        let answer = read(&mut transport, &query).or_else(|_| read(&mut transport, &query));
        let Ok(bytes) = &answer else {
            print(&name, answer.as_deref());
            continue;
        };
        let data = bytes.get(HEADER_SIZE..).unwrap_or_default().to_vec();
        if let Some((first, _)) = seen.iter().find(|(_, other)| *other == data) {
            println!("=== {name}: same as {first:02x} ===");
        } else {
            print(&name, answer.as_deref());
            seen.push((sub_cmd, data));
        }
    }
    Ok(())
}
