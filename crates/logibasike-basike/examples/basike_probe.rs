//! Keyboard diagnostics over the USB cable. The Flatpak ships it as `basike-probe`.
//!
//! Lists the HID interfaces and dumps the onboard blocks. Read-only, unless run
//! as `basike-probe two-macros`: see [`two_macros`].
//!
//! `0x84` (lighting) reads whole. `0x83` (key map) and `0x85` (macros) answer
//! with at most 247 of their 512 bytes. In the key map, header byte 2 picks what
//! comes back (`0` the keys, `1` the FN layer, `0x80` the FN layer from byte 120),
//! so this tries every value, looking for the rest of the keys.

use std::collections::BTreeMap;
use std::time::Duration;

use logibasike_basike::device::encode_macros;
use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::keymap::{DEFAULT_KEYMAP, Keymap, macro_entry};
use logibasike_basike::{
    BasikeKeyboard, Command, HEADER_SIZE, KeyboardLink, MacroEvent, Packet, ProtocolError,
    REPORT_ID, REPORT_SIZE, Transport,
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

const SLOT_V: usize = 34;
const SLOT_B: usize = 40;

/// The key map the app last wrote, so that this test changes only two keys of it.
fn app_keymap() -> Result<Keymap, Box<dyn std::error::Error>> {
    let path = openlogi_core::paths::config_dir()?.join("basike.json");
    let mut keymap = DEFAULT_KEYMAP;
    let json = match std::fs::read(&path) {
        Ok(json) => json,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!("no saved key map, starting from the default one");
            return Ok(keymap);
        }
        Err(error) => return Err(error.into()),
    };
    let saved: SavedKeymap = serde_json::from_slice(&json)?;
    println!("remaps kept from the app: {:?}", saved.remaps);
    for (slot, entry) in saved.remaps {
        // The last slot holds the trailer.
        if slot < 127 {
            keymap[slot * 4..slot * 4 + 4].copy_from_slice(&entry);
        }
    }
    Ok(keymap)
}

#[derive(serde::Deserialize)]
struct SavedKeymap {
    remaps: BTreeMap<usize, [u8; 4]>,
}

/// WRITES to the keyboard: two macros, `V` typing "aaa" and `B` typing "bbb".
/// Answers whether the header of a macro write is a directory of several macros,
/// and whether the last byte of a macro key picks one of them.
fn two_macros(transport: HidapiTransport) -> Result<(), Box<dyn std::error::Error>> {
    let typing = |hid_usage| {
        [false, true, false, true, false, true].map(|is_up| MacroEvent {
            delay_ms: 50,
            is_up,
            hid_usage,
        })
    };
    let (first, second) = (typing(0x04), typing(0x05));
    let macros: [(&str, &[MacroEvent]); 2] = [("aaa", &first), ("bbb", &second)];
    let mut keymap = app_keymap()?;
    for (slot, index) in [(SLOT_V, 0), (SLOT_B, 1)] {
        keymap[slot * 4..slot * 4 + 4].copy_from_slice(&macro_entry(index));
    }

    let link = transport.connection;
    let mut keyboard = BasikeKeyboard::new(transport, link);
    keyboard.set_macros(&macros)?;
    keyboard.set_keymap(&keymap)?;
    drop(keyboard);

    let mut transport = HidapiTransport::open_first()?;
    for (name, cmd, sent) in [
        ("macros", Command::GetMacro, &encode_macros(&macros)?[..]),
        ("key map", Command::GetKeymap, &keymap[..]),
    ] {
        let answer = read(&mut transport, &Packet::build_query(cmd, 0, LONGEST));
        print(name, answer.as_deref());
        let stored = answer?;
        let stored = stored.get(HEADER_SIZE..).unwrap_or_default();
        let compared = stored.len().min(sent.len());
        let same = compared > 0 && stored[..compared] == sent[..compared];
        println!("{name}: stored as sent: {same} ({compared} bytes compared)");
    }
    println!("Now press V (should type aaa) and B (should type bbb), once each.");
    Ok(())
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
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("two-macros") => return two_macros(transport),
        Some(other) => return Err(format!("unknown argument: {other}").into()),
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
