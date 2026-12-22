//! Reverse-engineered 520-byte HID Feature Report framing for `CDevG5KB` (Basike BA-KEY391).
//!
//! Verified on real hardware (`258a:019d`, `/dev/hidraw7`) and in `OemDrv.exe`:
//! - Byte `0`: `0x09` (HID Report ID)
//! - Byte `1`: `cmd_id` (e.g. `0x04` = SetLED, `0x84` = GetLED, `0x08` = SetRealData)
//! - Byte `2`: `sub_cmd` (normally `0x00`, or `0x02` for ReadPower)
//! - Byte `3`: `0x00`
//! - Byte `4`: `packet_total`
//! - Byte `5`: `packet_index` (0-based)
//!
//! `0x0c` (screen data) is the exception: it carries the packet index in byte
//! `4` and leaves byte `5` at zero.
//!
//! - Byte `6..8`: `chunk_len` (u16 LE, max `0x0200`)
//! - Bytes `8..520`: payload (up to 512 bytes, zero-padded)

use std::time::Duration;

use thiserror::Error;

pub const REPORT_ID: u8 = 0x09;
pub const HEADER_SIZE: usize = 8;
pub const CHUNK_SIZE: usize = 512;
pub const REPORT_SIZE: usize = HEADER_SIZE + CHUNK_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    ConfigOrKeys = 0x01,
    /// Writes the whole 512-byte key map.
    SetKeymap = 0x03,
    SetLed = 0x04,
    SetMacro = 0x05,
    Reset = 0x06,
    SetRealData = 0x08,
    GetPower = 0x09,
    SetOnboard = 0x0a,
    SetScreenParam = 0x0b,
    SendScreenData = 0x0c,
    SetScreenMode = 0x0d,
    SendSelfData = 0x0f,
    Query41 = 0x41,
    Query43 = 0x43,
    Query44 = 0x44,
    Query4A = 0x4a,
    GetPassword = 0x82,
    /// Read counterpart of [`Self::SetKeymap`], inferred from the `0x80` read
    /// flag of `0x04`/`0x84`. Not yet confirmed on hardware.
    GetKeymap = 0x83,
    GetLed = 0x84,
    /// Read counterpart of [`Self::SetMacro`]. Not yet confirmed on hardware.
    GetMacro = 0x85,
    GetGame = 0x86,
    ReadPower = 0x87,
    GetRealData = 0x88,
    GetLedRgbTab = 0x8a,
}

impl Command {
    #[must_use]
    pub const fn default_delay_ms(self) -> u64 {
        match self {
            Self::SetRealData | Self::SendSelfData | Self::SendScreenData => 7,
            Self::SetLed | Self::GetLed => 70,
            _ => 20,
        }
    }
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("transport I/O error: {0}")]
    Io(String),
    #[error("invalid report size: expected {REPORT_SIZE}, got {0}")]
    InvalidSize(usize),
    #[error("unexpected report ID: expected 0x{REPORT_ID:02x}, got 0x{0:02x}")]
    UnexpectedReportId(u8),
    #[error("command ID mismatch: sent 0x{expected:02x}, received 0x{actual:02x}")]
    CommandMismatch { expected: u8, actual: u8 },
    #[error("payload too large for single chunk: {0} bytes (max {CHUNK_SIZE})")]
    ChunkTooLarge(usize),
    #[error("invalid screen frame size: expected {expected} bytes, got {actual}")]
    InvalidFrameSize { expected: usize, actual: usize },
    #[error("conecte o cabo USB: pelo dongle 2.4 GHz o teclado não aceita configurações")]
    WiredRequired,
    #[error("macro name is too long: {0} bytes in UTF-16 (max 255)")]
    MacroNameTooLong(usize),
    #[error("macro is too long: {0} bytes")]
    MacroTooLong(usize),
}

#[derive(Debug, Clone)]
pub struct Packet {
    bytes: [u8; REPORT_SIZE],
}

impl Packet {
    pub fn build(
        cmd: Command,
        sub_cmd: u8,
        packet_total: u8,
        packet_index: u8,
        payload: &[u8],
    ) -> Result<Self, ProtocolError> {
        if payload.len() > CHUNK_SIZE {
            return Err(ProtocolError::ChunkTooLarge(payload.len()));
        }
        let mut bytes = [0u8; REPORT_SIZE];
        let len = u16::try_from(payload.len())
            .map_err(|_| ProtocolError::ChunkTooLarge(payload.len()))?;
        let len_le = len.to_le_bytes();
        bytes[0] = REPORT_ID;
        bytes[1] = cmd as u8;
        bytes[2] = sub_cmd;
        bytes[3] = 0x00;
        bytes[4] = packet_total;
        bytes[5] = packet_index;
        bytes[6] = len_le[0];
        bytes[7] = len_le[1];
        bytes[HEADER_SIZE..HEADER_SIZE + payload.len()].copy_from_slice(payload);
        Ok(Self { bytes })
    }

    /// Overrides the length field, which a read query uses for the size it wants.
    pub fn set_len(&mut self, len: u16) {
        self.bytes[6..8].copy_from_slice(&len.to_le_bytes());
    }

    /// Overrides header byte 3, always zero in what the vendor's software sends.
    pub fn set_byte3(&mut self, value: u8) {
        self.bytes[3] = value;
    }

    #[must_use]
    pub fn build_query(cmd: Command, sub_cmd: u8, expected_len: u16) -> Self {
        let mut bytes = [0u8; REPORT_SIZE];
        let len_le = expected_len.to_le_bytes();
        bytes[0] = REPORT_ID;
        bytes[1] = cmd as u8;
        bytes[2] = sub_cmd;
        bytes[3] = 0x00;
        bytes[4] = 1;
        bytes[5] = 0;
        bytes[6] = len_le[0];
        bytes[7] = len_le[1];
        Self { bytes }
    }

    pub fn build_chunked(
        cmd: Command,
        sub_cmd: u8,
        payload: &[u8],
    ) -> Result<Vec<Self>, ProtocolError> {
        if payload.is_empty() {
            return Ok(vec![Self::build(cmd, sub_cmd, 1, 0, &[])?]);
        }
        let total = u8::try_from(payload.len().div_ceil(CHUNK_SIZE))
            .map_err(|_| ProtocolError::Io("payload exceeds 255 packets".to_string()))?;
        (0..total)
            .zip(payload.chunks(CHUNK_SIZE))
            .map(|(index, chunk)| Self::build(cmd, sub_cmd, total, index, chunk))
            .collect()
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8; REPORT_SIZE] {
        &self.bytes
    }

    pub fn parse_response(
        raw: &[u8],
        expected_cmd: Command,
    ) -> Result<(u8, Vec<u8>), ProtocolError> {
        if raw.len() != REPORT_SIZE {
            return Err(ProtocolError::InvalidSize(raw.len()));
        }
        if raw[0] != REPORT_ID {
            return Err(ProtocolError::UnexpectedReportId(raw[0]));
        }
        if raw[1] != expected_cmd as u8 {
            return Err(ProtocolError::CommandMismatch {
                expected: expected_cmd as u8,
                actual: raw[1],
            });
        }
        let payload_len = u16::from_le_bytes([raw[6], raw[7]]) as usize;
        Ok((
            raw[2],
            raw[HEADER_SIZE..HEADER_SIZE + payload_len.min(CHUNK_SIZE)].to_vec(),
        ))
    }
}

pub trait Transport {
    fn send_feature_report(&mut self, data: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError>;
    fn get_feature_report(&mut self, buf: &mut [u8; REPORT_SIZE]) -> Result<usize, ProtocolError>;
    /// Reads one input report, or returns `0` if none arrives within `timeout`.
    fn read_input(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, ProtocolError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g5kb_header_layout() {
        let pkt = Packet::build_query(Command::GetLed, 0x00, 0x80);
        let b = pkt.as_bytes();
        assert_eq!(&b[..8], &[0x09, 0x84, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]);
    }
}
