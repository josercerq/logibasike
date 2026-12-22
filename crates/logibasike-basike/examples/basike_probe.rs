//! Keyboard diagnostics over the USB cable. The Flatpak ships it as `basike-probe`.
//!
//! Lists the HID interfaces and dumps the onboard blocks. Read-only.
//!
//! `0x84` (lighting) reads whole. `0x83` (key map) and `0x85` (macros) answer
//! only with the start of their 512 bytes: the firmware keeps the low byte of the
//! answer's length, and ignores header bytes 4 and 5. This tries what is left:
//! the longest answer that fits, header bytes 2 and 3, and reading on.

use std::time::Duration;

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{
    Command, HEADER_SIZE, KeyboardLink, Packet, ProtocolError, REPORT_ID, REPORT_SIZE, Transport,
};

/// Sends `query` and prints `reads` answers in a row, in case the later ones
/// carry on where the first stopped.
fn dump(
    transport: &mut HidapiTransport,
    query: &Packet,
    name: &str,
    reads: usize,
) -> Result<(), ProtocolError> {
    let sent = &query.as_bytes()[..HEADER_SIZE];
    println!("=== {name}: {sent:02x?} ===");
    transport.send_feature_report(query.as_bytes())?;
    for read in 1..=reads {
        std::thread::sleep(Duration::from_millis(70));
        let mut buf = [0u8; REPORT_SIZE];
        buf[0] = REPORT_ID;
        let received = transport.get_feature_report(&mut buf)?;
        println!("  read {read}: {received} bytes");
        for (row, bytes) in buf[..received].chunks(16).enumerate() {
            println!("  {:03x}: {bytes:02x?}", row * 16);
        }
    }
    Ok(())
}

/// The queries for one block, each with how many answers to read.
fn queries(cmd: Command) -> [(Packet, usize); 6] {
    /// With the 8-byte header, the longest answer whose length fits in a byte.
    const LONGEST: u16 = 0xff - 8;
    const PAGE: u16 = 0x80;
    let query = |sub_cmd, byte3, len| {
        let mut packet = Packet::build_query(cmd, sub_cmd, len);
        packet.set_byte3(byte3);
        packet
    };
    [
        (query(0, 0, LONGEST), 1),
        (query(0, 0, PAGE), 4),
        (query(0, 0, 0x200), 4),
        (query(1, 0, PAGE), 1),
        (query(PAGE.to_le_bytes()[0], 0, PAGE), 1),
        (query(0, 1, PAGE), 1),
    ]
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
    let mut all = vec![(
        "lighting",
        (Packet::build_query(Command::GetLed, 0x00, 0x80), 1),
    )];
    for (cmd, name) in [
        (Command::GetKeymap, "key map"),
        (Command::GetMacro, "macros"),
    ] {
        all.extend(queries(cmd).map(|query| (name, query)));
    }
    for (name, (query, reads)) in all {
        if let Err(error) = dump(&mut transport, &query, name, reads) {
            println!("  {error}");
        }
    }
    Ok(())
}
