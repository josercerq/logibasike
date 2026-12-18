//! High-level Basike BA-KEY391 client over an abstract [`Transport`].

use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::lighting::LedConfig;
use crate::protocol::{Command, Packet, ProtocolError, Transport, REPORT_ID, REPORT_SIZE};
use crate::screen::SCREEN_FRAME_BYTES;
use crate::ConnectionKind;

const MAX_RETRIES: u8 = 3;
const RETRY_BACKOFF: Duration = Duration::from_millis(60);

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

    /// Applies RGB lighting parameters (`cmd_id = 0x04`).
    pub fn set_led(&mut self, cfg: &LedConfig) -> Result<(), ProtocolError> {
        self.send_command(Command::SetLed, 0x00, &cfg.to_payload(), false)?;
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
}
