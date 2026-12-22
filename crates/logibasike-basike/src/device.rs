//! High-level Basike BA-KEY391 client over an abstract [`Transport`].

use std::thread;
use std::time::Duration;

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
    /// real capturada no Windows: `0x0d` (início) -> 127× `0x0c` -> `0x0d` (fim).
    ///
    /// O fim é enviado mesmo se um pacote falhar, para o teclado não ficar preso
    /// no modo de transferência.
    pub fn send_screen_frame(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        let pause = Duration::from_millis(Command::SendScreenData.default_delay_ms());
        self.send_screen_frame_paced(rgb565_be, pause)
    }

    /// [`Self::send_screen_frame`] with a chosen pause after each data packet.
    pub fn send_screen_frame_paced(
        &mut self,
        rgb565_be: &[u8],
        pause: Duration,
    ) -> Result<(), ProtocolError> {
        if rgb565_be.len() != SCREEN_FRAME_BYTES {
            return Err(ProtocolError::InvalidFrameSize {
                expected: SCREEN_FRAME_BYTES,
                actual: rgb565_be.len(),
            });
        }

        self.send_command(Command::SetScreenMode, &[0x40, 0x01, 0x00, 0x00, 0x00])?;
        let sent = self.send_screen_chunks(rgb565_be, pause);
        let ended = self.send_command(Command::SetScreenMode, &[0x00, 0x01, 0x00, 0x00, 0x00]);
        sent.and(ended)
    }

    fn send_screen_chunks(&mut self, frame: &[u8], pause: Duration) -> Result<(), ProtocolError> {
        for (index, chunk) in (0u8..).zip(frame.chunks(CHUNK_SIZE)) {
            // This command carries the packet index where the others carry the total.
            let packet = Packet::build(Command::SendScreenData, 0x00, index, 0x00, chunk)?;
            self.send_report(packet.as_bytes(), pause)?;
        }
        Ok(())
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
    /// Cada evento vai como `[hid_usage, is_up_0x00_ou_0x80, delay_hi, delay_lo]`.
    ///
    /// The payload names no macro slot, so the keyboard cannot tell two macros
    /// apart; see "Macros" in `PROTOCOL.md`.
    pub fn set_macro(&mut self, name: &str, events: &[MacroEvent]) -> Result<(), ProtocolError> {
        self.send_command(Command::SetMacro, &encode_macro(name, events)?)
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

fn encode_macro(name: &str, events: &[MacroEvent]) -> Result<Vec<u8>, ProtocolError> {
    let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let name_len =
        u8::try_from(name.len()).map_err(|_| ProtocolError::MacroNameTooLong(name.len()))?;

    let mut body = vec![name_len];
    body.extend_from_slice(&name);
    body.extend_from_slice(&[0x00, 0x00, 0x00]);
    for event in events {
        let [delay_hi, delay_lo] = event.delay_ms.to_be_bytes();
        let direction = if event.is_up { 0x80 } else { 0x00 };
        body.extend_from_slice(&[event.hid_usage, direction, delay_hi, delay_lo]);
    }
    let body_len =
        u16::try_from(body.len()).map_err(|_| ProtocolError::MacroTooLong(body.len()))?;

    let mut payload = vec![0x04, 0x00];
    payload.extend_from_slice(&body_len.to_le_bytes());
    payload.append(&mut body);
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records every report, answers `0x84` with `led`, and fails every send of
    /// the packet whose byte 4 is `fail_screen_packet`.
    #[derive(Default)]
    struct FakeTransport {
        sent: Vec<[u8; REPORT_SIZE]>,
        led: Vec<u8>,
        fail_screen_packet: Option<u8>,
    }

    impl Transport for FakeTransport {
        fn send_feature_report(&mut self, data: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError> {
            if data[1] == Command::SendScreenData as u8 && self.fail_screen_packet == Some(data[4])
            {
                return Err(ProtocolError::Io("unplugged".to_string()));
            }
            self.sent.push(*data);
            Ok(())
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

    #[test]
    fn macro_layout_matches_the_capture() {
        let events = [
            MacroEvent {
                delay_ms: 0x0132,
                is_up: false,
                hid_usage: 0x04,
            },
            MacroEvent {
                delay_ms: 50,
                is_up: true,
                hid_usage: 0x04,
            },
        ];
        assert_eq!(
            encode_macro("A", &events).expect("macro"),
            [
                0x04, 0x00, 14, 0x00, 2, b'A', 0x00, 0, 0, 0, 0x04, 0x00, 0x01, 0x32, 0x04, 0x80,
                0x00, 50,
            ]
        );
    }

    #[test]
    fn overlong_macro_name_is_an_error_not_a_truncated_length() {
        let result = encode_macro(&"x".repeat(128), &[]);
        assert!(matches!(result, Err(ProtocolError::MacroNameTooLong(256))));
    }
}
