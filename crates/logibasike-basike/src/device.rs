//! High-level Basike BA-KEY391 client over an abstract [`Transport`].

use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::KeyboardLink;
use crate::lighting::{LedConfig, LedEffect, Rgb};
use crate::protocol::{
    CHUNK_SIZE, Command, HEADER_SIZE, Packet, ProtocolError, REPORT_ID, REPORT_SIZE, Transport,
};
use crate::screen::SCREEN_FRAME_BYTES;

const MAX_RETRIES: u8 = 3;
const RETRY_BACKOFF: Duration = Duration::from_millis(60);
const LED_CFG_LEN: usize = 128;
/// The keyboard confirms each screen packet in about 70 ms.
const SCREEN_ACK_TIMEOUT: Duration = Duration::from_millis(500);
/// What the Windows software waits between the start confirmation and the first packet.
const SCREEN_START_PAUSE: Duration = Duration::from_millis(130);
/// Offsets in the LED block (`FillCfg_Other` @ `0x49b6a0`). Slot 0 belongs to `Off`.
const ACTIVE_EFFECT: usize = 0x0a;
const EFFECT_SLOTS: usize = 0x38;
/// Closes both the LED block and the key map.
const TRAILER: [u8; 2] = [0x5a, 0xa5];

/// One key transition inside a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEvent {
    pub delay_ms: u16,
    pub is_up: bool,
    pub hid_usage: u8,
}

pub struct BasikeKeyboard<T: Transport> {
    transport: T,
    connection: KeyboardLink,
}

impl<T: Transport> BasikeKeyboard<T> {
    pub fn new(transport: T, connection: KeyboardLink) -> Self {
        Self {
            transport,
            connection,
        }
    }

    pub fn connection(&self) -> KeyboardLink {
        self.connection
    }

    fn send_report(
        &mut self,
        report: &[u8; REPORT_SIZE],
        delay: Duration,
    ) -> Result<(), ProtocolError> {
        self.require_wired()?;
        let mut attempt = 0u8;
        loop {
            attempt += 1;
            match self.transport.send_feature_report(report) {
                Ok(()) => break,
                Err(_) if attempt < MAX_RETRIES => thread::sleep(RETRY_BACKOFF),
                Err(err) => return Err(err),
            }
        }
        thread::sleep(delay);
        Ok(())
    }

    fn send_command(&mut self, cmd: Command, payload: &[u8]) -> Result<(), ProtocolError> {
        let delay = Duration::from_millis(cmd.default_delay_ms());
        for packet in Packet::build_chunked(cmd, 0x00, payload)? {
            self.send_report(packet.as_bytes(), delay)?;
        }
        Ok(())
    }

    /// Reads the raw 128-byte onboard LED config block via `GetLED` (`0x84`).
    ///
    /// Verifies the `0x5a, 0xa5` magic trailer before returning so callers never
    /// perform a read-modify-write on invalid or uninitialized data.
    pub fn get_led_raw(&mut self) -> Result<[u8; LED_CFG_LEN], ProtocolError> {
        let query = Packet::build_query(Command::GetLed, 0x00, 0x80);
        self.send_report(
            query.as_bytes(),
            Duration::from_millis(Command::GetLed.default_delay_ms()),
        )?;

        let mut buf = [0u8; REPORT_SIZE];
        buf[0] = REPORT_ID;
        let n = self.transport.get_feature_report(&mut buf)?;
        if n < HEADER_SIZE + LED_CFG_LEN {
            return Err(ProtocolError::InvalidSize(n));
        }
        if buf[0] != REPORT_ID {
            return Err(ProtocolError::UnexpectedReportId(buf[0]));
        }
        if buf[1] != Command::GetLed as u8 {
            return Err(ProtocolError::CommandMismatch {
                expected: Command::GetLed as u8,
                actual: buf[1],
            });
        }

        let mut cfg = [0u8; LED_CFG_LEN];
        cfg.copy_from_slice(&buf[HEADER_SIZE..HEADER_SIZE + LED_CFG_LEN]);
        if cfg[0x7e..0x80] != TRAILER {
            return Err(ProtocolError::Io(format!(
                "invalid LED config trailer: {:02x?}",
                &cfg[0x7e..0x80]
            )));
        }
        Ok(cfg)
    }

    /// Applies RGB lighting parameters via read-modify-write (`0x84` -> `0x04`).
    ///
    /// Only the active effect and that effect's own slot change. The Windows driver
    /// has a second layout (`FillCfg_LowDaly` @ `0x49b4b0`) that this keyboard does
    /// not use: its offsets hold unrelated settings in the factory block.
    pub fn set_led(&mut self, cfg: &LedConfig) -> Result<(), ProtocolError> {
        let mut block = self.get_led_raw()?;
        block[ACTIVE_EFFECT] = cfg.effect.hw_id();
        if cfg.effect != LedEffect::Off {
            let (brightness, speed_color) = cfg.as_entry().encode();
            let slot = EFFECT_SLOTS + usize::from(cfg.effect.hw_id()) * 2;
            block[slot] = brightness;
            block[slot + 1] = speed_color;
        }
        self.send_command(Command::SetLed, &block)
    }

    /// Sends a live solid RGB color frame over wired USB (`CMD 0x08`, 126 LEDs).
    /// Reverts automatically to the onboard effect when streaming stops.
    pub fn set_live_solid_color(&mut self, color: Rgb) -> Result<(), ProtocolError> {
        self.send_command(
            Command::SetRealData,
            &[color.r, color.g, color.b].repeat(126),
        )
    }

    /// Sincroniza data e hora da telinha TFT (`cmd_id = 0x0b`, 14 bytes capturados via USB).
    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per calendar field of the wire payload"
    )]
    pub fn sync_screen_clock(
        &mut self,
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        weekday: u8,
    ) -> Result<(), ProtocolError> {
        let [yr_lo, yr_hi] = year.to_le_bytes();
        let payload = [
            0x18, 0x00, 0x00, yr_lo, yr_hi, month, day, hour, minute, second, weekday, 0x08, 0x60,
            0x1b,
        ];
        self.send_command(Command::SetScreenParam, &payload)
    }

    /// Envia um frame `240x135` RGB565 Big-Endian (`64.800` bytes) usando a sequência
    /// real capturada no Windows: `0x0d` (início) -> 127× `0x0c` -> `0x0d` (fim), cada
    /// envio só depois de o teclado confirmar o anterior.
    ///
    /// O fim é enviado mesmo se um pacote falhar, para o teclado não ficar preso
    /// no modo de transferência.
    pub fn send_screen_frame(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        if rgb565_be.len() != SCREEN_FRAME_BYTES {
            return Err(ProtocolError::InvalidFrameSize {
                expected: SCREEN_FRAME_BYTES,
                actual: rgb565_be.len(),
            });
        }

        self.send_command(Command::SetScreenMode, &[0x40, 0x01, 0x00, 0x00, 0x00])?;
        let sent = self.send_screen_chunks(rgb565_be);
        let ended = self.send_command(Command::SetScreenMode, &[0x00, 0x01, 0x00, 0x00, 0x00]);
        sent.and(ended)
    }

    fn send_screen_chunks(&mut self, frame: &[u8]) -> Result<(), ProtocolError> {
        // The start marker carries 1 in byte 4, and that is what gets confirmed.
        let mut confirms = self.wait_screen_ack(1)?;
        thread::sleep(SCREEN_START_PAUSE);
        let delay = Duration::from_millis(Command::SendScreenData.default_delay_ms());
        for (index, chunk) in (0u8..).zip(frame.chunks(CHUNK_SIZE)) {
            // This command carries the packet index where the others carry the total.
            let packet = Packet::build(Command::SendScreenData, 0x00, index, 0x00, chunk)?;
            if confirms {
                self.send_report(packet.as_bytes(), Duration::ZERO)?;
                confirms = self.wait_screen_ack(index)?;
            } else {
                self.send_report(packet.as_bytes(), delay)?;
            }
        }
        Ok(())
    }

    /// Waits for `09 0a 06 01 <byte 4 of the packet>`. Returns `false` on timeout, so
    /// a keyboard that does not confirm still gets the picture at a fixed pace.
    fn wait_screen_ack(&mut self, byte4: u8) -> Result<bool, ProtocolError> {
        let deadline = Instant::now() + SCREEN_ACK_TIMEOUT;
        let mut report = [0u8; 64];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let read = self.transport.read_input(&mut report, left)?;
            if read == 0 {
                return Ok(false);
            }
            // Key presses share this interface, so anything else is skipped.
            if report[..read].starts_with(&[REPORT_ID, 0x0a, 0x06, 0x01, byte4]) {
                return Ok(true);
            }
        }
    }

    /// Grava o mapa de teclas (`cmd_id = 0x03`, 512 bytes = 128 slots × 4 bytes).
    /// Exige o trailer mágico `0x5a, 0xa5` nos últimos 2 bytes por segurança.
    pub fn set_keymap(&mut self, slots: &[u8; 512]) -> Result<(), ProtocolError> {
        if slots[510..512] != TRAILER {
            return Err(ProtocolError::Io(format!(
                "invalid keymap trailer: {:02x?}",
                &slots[510..512]
            )));
        }
        self.send_command(Command::SetKeymap, slots)
    }

    /// Grava uma macro (`cmd_id = 0x05`, nome em UTF-16LE + eventos de 4 bytes).
    /// Cada evento vai como `[is_up_0x00_ou_0x80, delay_hi, delay_lo, hid_usage]`.
    ///
    /// Replaces every macro on the keyboard.
    pub fn set_macro(&mut self, name: &str, events: &[MacroEvent]) -> Result<(), ProtocolError> {
        self.set_macros(&[(name, events)])
    }

    /// Several macros in one write. Not confirmed on hardware for more than one;
    /// see "Macros" in `PROTOCOL.md`.
    pub fn set_macros(&mut self, macros: &[(&str, &[MacroEvent])]) -> Result<(), ProtocolError> {
        self.send_command(Command::SetMacro, &encode_macros(macros)?)
    }

    /// The receiver has no 520-byte feature report and stalls the request, which
    /// surfaces as a bare "Broken pipe". Refusing first gives a useful message.
    fn require_wired(&self) -> Result<(), ProtocolError> {
        match self.connection {
            KeyboardLink::Wired => Ok(()),
            KeyboardLink::Wireless24G => Err(ProtocolError::WiredRequired),
        }
    }
}

/// A directory of `[offset, length]` pairs, then the macros it points to.
pub fn encode_macros(macros: &[(&str, &[MacroEvent])]) -> Result<Vec<u8>, ProtocolError> {
    let bodies = macros
        .iter()
        .map(|(name, events)| encode_macro_body(name, events))
        .collect::<Result<Vec<_>, _>>()?;
    let mut offset = bodies.len() * 4;
    let mut payload = Vec::new();
    for body in &bodies {
        for field in [offset, body.len()] {
            let field = u16::try_from(field).map_err(|_| ProtocolError::MacroTooLong(field))?;
            payload.extend_from_slice(&field.to_le_bytes());
        }
        offset += body.len();
    }
    payload.extend(bodies.into_iter().flatten());
    Ok(payload)
}

fn encode_macro_body(name: &str, events: &[MacroEvent]) -> Result<Vec<u8>, ProtocolError> {
    let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let name_len =
        u8::try_from(name.len()).map_err(|_| ProtocolError::MacroNameTooLong(name.len()))?;

    let mut body = vec![name_len];
    body.extend_from_slice(&name);
    for event in events {
        let [delay_hi, delay_lo] = event.delay_ms.to_be_bytes();
        let direction = if event.is_up { 0x80 } else { 0x00 };
        body.extend_from_slice(&[direction, delay_hi, delay_lo, event.hid_usage]);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Records every report, answers `0x84` with `led`, and fails every send of
    /// the packet whose byte 4 is `fail_screen_packet`.
    #[derive(Default)]
    struct FakeTransport {
        sent: Vec<[u8; REPORT_SIZE]>,
        led: Vec<u8>,
        fail_screen_packet: Option<u8>,
        /// Answers screen packets the way the keyboard does, after a key press.
        confirms: bool,
        inputs: VecDeque<Vec<u8>>,
    }

    impl Transport for FakeTransport {
        fn send_feature_report(&mut self, data: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError> {
            if data[1] == Command::SendScreenData as u8 && self.fail_screen_packet == Some(data[4])
            {
                return Err(ProtocolError::Io("unplugged".to_string()));
            }
            assert!(
                self.inputs.is_empty(),
                "sent before the confirmation was read"
            );
            if self.confirms {
                self.inputs.push_back(vec![0x07, 0x00, 0x04]);
                self.inputs
                    .push_back(vec![REPORT_ID, 0x0a, 0x06, 0x01, data[4], 0, 0, 0]);
            }
            self.sent.push(*data);
            Ok(())
        }

        fn read_input(&mut self, buf: &mut [u8], _: Duration) -> Result<usize, ProtocolError> {
            let Some(report) = self.inputs.pop_front() else {
                return Ok(0);
            };
            buf[..report.len()].copy_from_slice(&report);
            Ok(report.len())
        }

        fn get_feature_report(
            &mut self,
            buf: &mut [u8; REPORT_SIZE],
        ) -> Result<usize, ProtocolError> {
            buf[1] = Command::GetLed as u8;
            buf[HEADER_SIZE..HEADER_SIZE + self.led.len()].copy_from_slice(&self.led);
            Ok(HEADER_SIZE + self.led.len())
        }
    }

    fn keyboard(transport: FakeTransport) -> BasikeKeyboard<FakeTransport> {
        BasikeKeyboard::new(transport, KeyboardLink::Wired)
    }

    #[test]
    fn screen_frame_is_framed_and_indexed() {
        let mut kb = keyboard(FakeTransport::default());
        kb.send_screen_frame(&vec![0xab; SCREEN_FRAME_BYTES])
            .expect("frame");
        let sent = &kb.transport.sent;
        assert_eq!(sent.len(), 129);
        assert_eq!(sent[0][8], 0x40);
        assert_eq!(sent[1][..8], [0x09, 0x0c, 0, 0, 0, 0, 0x00, 0x02]);
        assert_eq!(sent[127][..8], [0x09, 0x0c, 0, 0, 126, 0, 0x20, 0x01]);
        assert_eq!(sent[128][8], 0x00);
    }

    #[test]
    fn every_screen_packet_waits_for_the_keyboard() {
        let mut kb = keyboard(FakeTransport {
            confirms: true,
            ..FakeTransport::default()
        });
        kb.send_screen_frame(&vec![0xab; SCREEN_FRAME_BYTES])
            .expect("frame");
        assert_eq!(kb.transport.sent.len(), 129);
    }

    #[test]
    fn failed_screen_upload_still_leaves_transfer_mode() {
        let mut kb = keyboard(FakeTransport {
            fail_screen_packet: Some(3),
            ..FakeTransport::default()
        });
        kb.send_screen_frame(&vec![0; SCREEN_FRAME_BYTES])
            .expect_err("packet 3 fails");
        let last = kb.transport.sent.last().expect("end marker");
        assert_eq!(last[1], Command::SetScreenMode as u8);
        assert_eq!(last[8], 0x00);
    }

    #[test]
    fn screen_upload_needs_the_cable() {
        let mut kb = BasikeKeyboard::new(FakeTransport::default(), KeyboardLink::Wireless24G);
        let result = kb.send_screen_frame(&vec![0; SCREEN_FRAME_BYTES]);
        assert!(matches!(result, Err(ProtocolError::WiredRequired)));
        assert!(kb.transport.sent.is_empty());
    }

    #[test]
    fn nothing_is_sent_through_the_receiver() {
        let mut kb = BasikeKeyboard::new(FakeTransport::default(), KeyboardLink::Wireless24G);
        let mut keymap = [0; 512];
        keymap[510..].copy_from_slice(&TRAILER);
        for result in [
            kb.set_led(&LedConfig::default()),
            kb.set_live_solid_color(Rgb::new(1, 2, 3)),
            kb.sync_screen_clock(2026, 1, 1, 0, 0, 0, 4),
            kb.set_keymap(&keymap),
            kb.set_macro("a", &[]),
        ] {
            assert!(matches!(result, Err(ProtocolError::WiredRequired)));
        }
        assert!(kb.transport.sent.is_empty());
    }

    #[test]
    fn set_led_refuses_a_block_without_the_trailer() {
        let mut kb = keyboard(FakeTransport {
            led: vec![0; LED_CFG_LEN],
            ..FakeTransport::default()
        });
        kb.set_led(&LedConfig::default()).expect_err("no trailer");
        assert_eq!(kb.transport.sent.len(), 1, "only the read went out");
    }

    /// Read from a real keyboard right after a factory reset (FN+Esc).
    fn factory_led_block() -> Vec<u8> {
        let mut block = vec![0; LED_CFG_LEN];
        for (offset, bytes) in [
            (0x01, &[0x03, 0x03][..]),
            (0x06, &[0x13, 0x04, 0x0b, 0x00, 0x0b, 0x20, 0x01, 0x01]),
            (0x0f, &[0x04, 0x04]),
            (0x17, &[0x99, 0x06]),
            (0x22, &[0x01, 0x00, 0x04, 0x04, 0x25]),
            (0x2d, &[0x04, 0x04]),
            (0x32, &[0x63, 0x01, 0x01]),
            (0x37, &[0x01, 0xff, 0xff]),
            (0x74, &[0x14; 10]),
            (0x7e, &TRAILER),
        ] {
            block[offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        for entry in block[0x3a..0x74].as_chunks_mut::<2>().0 {
            *entry = [0x14, 0x17];
        }
        block
    }

    #[test]
    fn set_led_changes_only_the_effect_it_applies() {
        for (effect, slot) in [
            (LedEffect::FixedOn, 0x3a),
            (LedEffect::Rainbow, 0x3e),
            (LedEffect::RotatingStorm, 0x60),
        ] {
            let mut kb = keyboard(FakeTransport {
                led: factory_led_block(),
                ..FakeTransport::default()
            });
            kb.set_led(&LedConfig {
                effect,
                brightness: 5,
                speed: 2,
                ..LedConfig::default()
            })
            .expect("write");
            let mut expected = factory_led_block();
            expected[0x0a] = effect.hw_id();
            expected[slot..slot + 2].copy_from_slice(&[24, 0x27]);
            let sent = &kb.transport.sent[1][HEADER_SIZE..HEADER_SIZE + LED_CFG_LEN];
            assert_eq!(sent, expected, "{effect:?}");
        }
    }

    #[test]
    fn turning_the_lights_off_keeps_every_effect() {
        let mut kb = keyboard(FakeTransport {
            led: factory_led_block(),
            ..FakeTransport::default()
        });
        kb.set_led(&LedConfig {
            effect: LedEffect::Off,
            ..LedConfig::default()
        })
        .expect("write");
        let mut expected = factory_led_block();
        expected[0x0a] = 0;
        let sent = &kb.transport.sent[1][HEADER_SIZE..HEADER_SIZE + LED_CFG_LEN];
        assert_eq!(sent, expected);
    }

    #[test]
    fn keymap_without_the_trailer_is_never_sent() {
        let mut kb = keyboard(FakeTransport::default());
        kb.set_keymap(&[0; 512]).expect_err("no trailer");
        assert!(kb.transport.sent.is_empty());
    }

    /// `macronova`, recorded and written by the Windows software.
    #[test]
    fn macro_matches_the_windows_capture() {
        let events = [
            (0x5d, false, 0x04),
            (0x4e, false, 0x16),
            (0x10, true, 0x04),
            (0x1f, false, 0x07),
            (0x5e, true, 0x16),
            (0x3f, false, 0x04),
            (0x0f, false, 0x1a),
            (0x1f, true, 0x07),
            (0x3f, true, 0x04),
            (0x00, true, 0x1a),
        ]
        .map(|(delay_ms, is_up, hid_usage)| MacroEvent {
            delay_ms,
            is_up,
            hid_usage,
        });
        assert_eq!(
            encode_macros(&[("macronova", &events)]).expect("macro"),
            [
                0x04, 0x00, 0x3b, 0x00, 0x12, 0x6d, 0x00, 0x61, 0x00, 0x63, 0x00, 0x72, 0x00, 0x6f,
                0x00, 0x6e, 0x00, 0x6f, 0x00, 0x76, 0x00, 0x61, 0x00, 0x00, 0x00, 0x5d, 0x04, 0x00,
                0x00, 0x4e, 0x16, 0x80, 0x00, 0x10, 0x04, 0x00, 0x00, 0x1f, 0x07, 0x80, 0x00, 0x5e,
                0x16, 0x00, 0x00, 0x3f, 0x04, 0x00, 0x00, 0x0f, 0x1a, 0x80, 0x00, 0x1f, 0x07, 0x80,
                0x00, 0x3f, 0x04, 0x80, 0x00, 0x00, 0x1a,
            ]
        );
    }

    #[test]
    fn overlong_macro_name_is_an_error_not_a_truncated_length() {
        let result = encode_macros(&[(&"x".repeat(128), &[])]);
        assert!(matches!(result, Err(ProtocolError::MacroNameTooLong(256))));
    }

    #[test]
    fn each_macro_has_its_own_place_in_the_directory() {
        let event = |hid_usage| MacroEvent {
            delay_ms: 50,
            is_up: false,
            hid_usage,
        };
        assert_eq!(
            encode_macros(&[("a", &[event(4)]), ("", &[event(5)])]).expect("macros"),
            [
                0x08, 0x00, 0x07, 0x00, 0x0f, 0x00, 0x05, 0x00, 0x02, 0x61, 0x00, 0x00, 0x00, 0x32,
                0x04, 0x00, 0x00, 0x00, 0x32, 0x05,
            ]
        );
    }
}
