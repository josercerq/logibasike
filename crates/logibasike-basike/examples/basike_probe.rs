//! Read-only dump of the keyboard's onboard blocks over the USB cable.
//!
//! `0x84` (lighting) is confirmed. `0x83` (key map) and `0x85` (macros) are the
//! read commands the protocol suggests; this shows whether the firmware answers.

use std::time::Duration;

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{
    Command, KeyboardLink, Packet, ProtocolError, REPORT_ID, REPORT_SIZE, Transport,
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut transport = HidapiTransport::open_first()?;
    println!("Opened via {:?}", transport.connection);
    if transport.connection != KeyboardLink::Wired {
        return Err("connect the USB cable first".into());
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
