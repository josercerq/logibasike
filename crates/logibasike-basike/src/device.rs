//! High-level Basike BA-KEY391 client over an abstract [`Transport`].

use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::lighting::{LedConfig, Rgb};
use crate::protocol::{
    Command, Packet, ProtocolError, Transport, HEADER_SIZE, REPORT_ID, REPORT_SIZE,
};
use crate::screen::SCREEN_FRAME_BYTES;
use crate::ConnectionKind;

const MAX_RETRIES: u8 = 3;
const RETRY_BACKOFF: Duration = Duration::from_millis(60);
const LED_CFG_LEN: usize = 128;
const LED_TRAILER: [u8; 2] = [0x5a, 0xa5];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerState {
    pub raw_level: u8,
    pub charging: bool,
}

pub struct BasikeKeyboard<T: Transport> {
    transport: T,
    connection: ConnectionKind,
}

impl<T: Transport> BasikeKeyboard<T> {
    pub fn new(transport: T, connection: ConnectionKind) -> Self {
        Self {
            transport,
            connection,
        }
    }

    pub fn connection(&self) -> ConnectionKind {
        self.connection
    }

    pub fn into_inner(self) -> T {
        self.transport
    }

    pub fn send_command(
        &mut self,
        cmd: Command,
        sub_cmd: u8,
        payload: &[u8],
        expect_response: bool,
    ) -> Result<Option<(u8, Vec<u8>)>, ProtocolError> {
        let packets = Packet::build_chunked(cmd, sub_cmd, payload)?;
        let delay = Duration::from_millis(cmd.default_delay_ms());
        let mut last_response = None;

        for pkt in &packets {
            let mut attempt = 0u8;
            loop {
                attempt += 1;
                match self.transport.send_feature_report(pkt.as_bytes()) {
                    Ok(()) => break,
                    Err(_) if attempt < MAX_RETRIES => thread::sleep(RETRY_BACKOFF),
                    Err(err) => return Err(err),
                }
            }
            thread::sleep(delay);

            if expect_response {
                let mut buf = [0u8; REPORT_SIZE];
                buf[0] = REPORT_ID;
                self.transport.get_feature_report(&mut buf)?;
                last_response = Some(Packet::parse_response(&buf, cmd)?);
            }
        }
        Ok(last_response)
    }

    /// Reads the raw 128-byte onboard LED config block via `GetLED` (`0x84`).
    ///
    /// Verifies the `0x5a, 0xa5` magic trailer before returning so callers never
    /// perform a read-modify-write on invalid or uninitialized data.
    pub fn get_led_raw(&mut self) -> Result<[u8; LED_CFG_LEN], ProtocolError> {
        let query = Packet::build_query(Command::GetLed, 0x00, LED_CFG_LEN as u16);
        self.transport.send_feature_report(query.as_bytes())?;
        thread::sleep(Duration::from_millis(Command::GetLed.default_delay_ms()));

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
        if cfg[0x7e..0x80] != LED_TRAILER {
            return Err(ProtocolError::Io(format!(
                "invalid LED config trailer: {:02x?}",
                &cfg[0x7e..0x80]
            )));
        }
        Ok(cfg)
    }

    /// Reads battery level and charging flag (`cmd_id = 0x09`, `sub_cmd = 0x01`).
    pub fn get_power(&mut self) -> Result<PowerState, ProtocolError> {
        let (_sub, data) = self
            .send_command(Command::GetPower, 0x01, &[], true)?
            .ok_or(ProtocolError::NoResponse(MAX_RETRIES))?;
        let raw_level = data.first().copied().unwrap_or(0);
        Ok(PowerState {
            raw_level,
            charging: raw_level == 0xff,
        })
    }

    /// Applies RGB lighting parameters safely via read-modify-write (`0x84` -> `0x04`).
    ///
    /// Preserves all unrelated onboard bytes and the `0x5a, 0xa5` trailer so
    /// dual-boot Windows settings and other effect slots are never wiped.
    pub fn set_led(&mut self, cfg: &LedConfig) -> Result<(), ProtocolError> {
        let mut block = self.get_led_raw()?;
        let (bri, spd_col) = cfg.as_entry().encode();
        let hw_id = cfg.effect.hw_id();

        // Layout 1 (FillCfg_LowDaly @ 0x49b4b0)
        block[0x06] = cfg.direction as u8;
        block[0x21] = hw_id;
        block[0x22] = bri;
        block[0x23] = spd_col;
        let slot = 0x53 + (hw_id as usize) * 2;
        if slot + 1 < 0x7e {
            block[slot] = bri;
            block[slot + 1] = spd_col;
        }

        // Layout 2 (FillCfg_Other @ 0x49b6a0)
        block[0x0a] = hw_id;
        block[0x38] = 0xff;
        block[0x39] = 0xff;
        for i in 0..19usize {
            let off = 0x3a + i * 2;
            block[off] = bri;
            block[off + 1] = spd_col;
        }

        block[0x7e..0x80].copy_from_slice(&LED_TRAILER);

        self.send_command(Command::SetLed, 0x00, &block, false)?;
        Ok(())
    }

    /// Sends a live solid RGB color frame over wired USB (`CMD 0x08`, 126 LEDs).
    /// Reverts automatically to the onboard effect when streaming stops.
    pub fn set_live_solid_color(&mut self, color: Rgb) -> Result<(), ProtocolError> {
        if self.connection != ConnectionKind::Wired {
            return Err(ProtocolError::WiredRequired);
        }
        const LED_COUNT: usize = 126;
        let mut payload = [0u8; LED_COUNT * 3];
        for i in 0..LED_COUNT {
            let off = i * 3;
            payload[off] = color.r;
            payload[off + 1] = color.g;
            payload[off + 2] = color.b;
        }
        self.send_command(Command::SetRealData, 0x00, &payload, false)?;
        Ok(())
    }

    /// Selects an active onboard profile index (`cmd_id = 0x0a`).
    pub fn set_onboard_profile(&mut self, profile_index: u8) -> Result<(), ProtocolError> {
        self.send_command(Command::SetOnboard, 0x00, &[profile_index], false)?;
        Ok(())
    }

    /// Sends TFT screen parameters or clock sync (`cmd_id = 0x0b`).
    pub fn set_screen_param(&mut self, payload: &[u8]) -> Result<(), ProtocolError> {
        self.send_command(Command::SetScreenParam, 0x00, payload, false)?;
        Ok(())
    }

    /// Uploads a raw `240x135` RGB565 Big-Endian frame (`64,800` bytes) via `cmd_id = 0x0f`.
    ///
    /// Returns [`ProtocolError::WiredRequired`] when connected over 2.4 GHz wireless.
    pub fn send_screen_frame(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        if self.connection != ConnectionKind::Wired {
            return Err(ProtocolError::WiredRequired);
        }
        if rgb565_be.len() != SCREEN_FRAME_BYTES {
            return Err(ProtocolError::InvalidFrameSize {
                expected: SCREEN_FRAME_BYTES,
                actual: rgb565_be.len(),
            });
        }
        self.send_command(Command::SendSelfData, 0x00, rgb565_be, false)?;
        Ok(())
    }

    /// Factory reset (`cmd_id = 0x06`, empty payload).
    pub fn reset_factory(&mut self) -> Result<(), ProtocolError> {
        self.send_command(Command::Reset, 0x00, &[], false)?;
        Ok(())
    }

    /// Sincroniza data e hora da telinha TFT (`cmd_id = 0x0b`, 14 bytes capturados via USB).
    #[allow(clippy::too_many_arguments)]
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
        self.send_command(Command::SetScreenParam, 0x00, &payload, false)?;
        Ok(())
    }

    /// Envia um frame `240x135` RGB565 Big-Endian (`64.800` bytes) usando a sequência
    /// real capturada no Windows: `0x0d` (início) -> 127× `0x0c` -> `0x0d` (fim).
    pub fn send_screen_frame_captured(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        if self.connection != ConnectionKind::Wired {
            return Err(ProtocolError::WiredRequired);
        }
        if rgb565_be.len() != SCREEN_FRAME_BYTES {
            return Err(ProtocolError::InvalidFrameSize {
                expected: SCREEN_FRAME_BYTES,
                actual: rgb565_be.len(),
            });
        }

        // Início de transferência
        self.send_command(Command::SetScreenMode, 0x00, &[0x40, 0x01, 0x00, 0x00, 0x00], false)?;

        // 127 chunks de até 512 bytes (126x512 + 1x288 = 64.800 bytes)
        let delay = Duration::from_millis(Command::SendScreenData.default_delay_ms());
        for (seq, chunk) in rgb565_be.chunks(512).enumerate() {
            let mut pkt = [0u8; REPORT_SIZE];
            let len = chunk.len() as u16;
            pkt[0] = REPORT_ID;
            pkt[1] = Command::SendScreenData as u8;
            pkt[2] = 0x00;
            pkt[3] = 0x00;
            pkt[4] = seq as u8;
            pkt[5] = 0x00;
            pkt[6] = (len & 0xff) as u8;
            pkt[7] = (len >> 8) as u8;
            pkt[HEADER_SIZE..HEADER_SIZE + chunk.len()].copy_from_slice(chunk);

            let mut attempt = 0u8;
            loop {
                attempt += 1;
                match self.transport.send_feature_report(&pkt) {
                    Ok(()) => break,
                    Err(_) if attempt < MAX_RETRIES => thread::sleep(RETRY_BACKOFF),
                    Err(err) => return Err(err),
                }
            }
            thread::sleep(delay);
        }

        // Fim de transferência
        self.send_command(Command::SetScreenMode, 0x00, &[0x00, 0x01, 0x00, 0x00, 0x00], false)?;
        Ok(())
    }

    /// Grava o mapa de teclas (`cmd_id = 0x03`, 512 bytes = 128 slots × 4 bytes).
    /// Exige o trailer mágico `0x5a, 0xa5` nos últimos 2 bytes por segurança.
    pub fn set_keymap(&mut self, slots: &[u8; 512]) -> Result<(), ProtocolError> {
        if slots[510..512] != LED_TRAILER {
            return Err(ProtocolError::Io(format!(
                "invalid keymap trailer: {:02x?}",
                &slots[510..512]
            )));
        }
        self.send_command(Command::SetMacro, 0x00, slots, false)?;
        Ok(())
    }

    /// Grava uma macro (`cmd_id = 0x05`, nome em UTF-16LE + eventos de 4 bytes).
    /// Cada evento em `events` segue `[delay_hi, delay_lo, is_up_0x00_ou_0x80, hid_usage]`.
    pub fn set_macro_data(
        &mut self,
        name: &str,
        events: &[(u16, bool, u8)],
    ) -> Result<(), ProtocolError> {
        let name_utf16: Vec<u8> = name
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let mut payload = Vec::with_capacity(7 + name_utf16.len() + events.len() * 4);
        payload.push(0x04);
        payload.push(0x00);
        payload.push(0x00); // inner len lo (preenchido abaixo)
        payload.push(0x00); // inner len hi
        payload.push(name_utf16.len() as u8);
        payload.extend_from_slice(&name_utf16);
        payload.extend_from_slice(&[0x00, 0x00, 0x00]);
        for &(delay_ms, is_up, hid_usage) in events {
            let [d_hi, d_lo] = delay_ms.to_be_bytes();
            payload.push(hid_usage);
            payload.push(if is_up { 0x80 } else { 0x00 });
            payload.push(d_hi);
            payload.push(d_lo);
        }
        let inner_len = (payload.len().saturating_sub(4)) as u16;
        let [i_lo, i_hi] = inner_len.to_le_bytes();
        payload[2] = i_lo;
        payload[3] = i_hi;
        self.send_command(Command::SetMacroData, 0x00, &payload, false)?;
        Ok(())
    }
}
