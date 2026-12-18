use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{Command, Packet, Transport, REPORT_ID, REPORT_SIZE};

fn query(t: &mut HidapiTransport, cmd: Command, sub: u8, name: &str) {
    let pkt = Packet::build(cmd, sub, 1, 0, &[]).unwrap();
    if let Err(e) = t.send_feature_report(pkt.as_bytes()) {
        println!("{name}: send err: {e}");
        return;
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = REPORT_ID;
    match t.get_feature_report(&mut buf) {
        Ok(n) => {
            println!("=== {name} (cmd=0x{:02x}) -> {n} bytes ===", cmd as u8);
            for (i, chunk) in buf[..n.min(96)].chunks(16).enumerate() {
                print!("  {:02x}: ", i * 16);
                for b in chunk { print!("{b:02x} "); }
                println!();
            }
        }
        Err(e) => println!("{name}: get err: {e}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut t = HidapiTransport::open_first()?;
    println!("Opened via {:?}", t.connection);
    query(&mut t, Command::GetPower, 0x01, "GetPower/Info");
    query(&mut t, Command::Query41, 0x00, "Query41");
    query(&mut t, Command::Query43, 0x00, "Query43");
    query(&mut t, Command::Query44, 0x00, "Query44");
    query(&mut t, Command::Query4A, 0x00, "Query4A");
    Ok(())
}
