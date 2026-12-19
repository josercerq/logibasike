//! Reverse-engineered 520-byte HID Feature Report framing for `CDevG5KB` (Basike BA-KEY391).
//!
//! Verified on real hardware (`258a:019d`, `/dev/hidraw7`) and in `OemDrv.exe`:
//! - Byte `0`: `0x09` (HID Report ID)
//! - Byte `1`: `cmd_id` (e.g. `0x04` = SetLED, `0x84` = GetLED, `0x08` = SetRealData)
//! - Byte `2`: `sub_cmd` (normally `0x00`, or `0x02` for ReadPower)
//! - Byte `3`: `0x00`
//! - Byte `4`: `packet_total`
//! - Byte `5`: `packet_index` (0-based)
//! - Byte `6..8`: `chunk_len` (u16 LE, max `0x0200`)
//! - Bytes `8..520`: payload (up to 512 bytes, zero-padded)

use thiserror::Error;

pub const REPORT_ID: u8 = 0x09;
pub const HEADER_SIZE: usize = 8;
pub const CHUNK_SIZE: usize = 512;
pub const REPORT_SIZE: usize = HEADER_SIZE + CHUNK_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    ConfigOrKeys = 0x01,
    SetMacro = 0x03,
    SetLed = 0x04,
    SetMacroData = 0x05,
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
    GetMacro = 0x85,
    GetLed = 0x84,
    GetGame = 0x86,
    ReadPower = 0x87,
    GetRealData = 0x88,
    GetLedRgbTab = 0x8a,
}

impl Command {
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
    #[error("checksum mismatch: expected 0x{expected:02x}, received 0x{actual:02x}")]
    ChecksumMismatch { expected: u8, actual: u8 },
    #[error("payload too large for single chunk: {0} bytes (max {CHUNK_SIZE})")]
    ChunkTooLarge(usize),
    #[error("invalid screen frame size: expected {expected} bytes, got {actual}")]
    InvalidFrameSize { expected: usize, actual: usize },
    #[error("screen image upload requires a wired USB connection (258a:019d)")]
    WiredRequired,
    #[error("device offline or did not respond after {0} retries")]
    NoResponse(u8),
}

pub fn compute_checksum(report: &[u8; REPORT_SIZE]) -> u8 {
    report[2..].iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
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
        let len_le = (payload.len() as u16).to_le_bytes();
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
        let chunks: Vec<&[u8]> = payload.chunks(CHUNK_SIZE).collect();
        let total = chunks
            .len()
            .try_into()
            .map_err(|_| ProtocolError::Io("payload exceeds 255 packets".to_string()))?;
        let mut out = Vec::with_capacity(chunks.len());
        for (idx, chunk) in chunks.iter().enumerate() {
            out.push(Self::build(cmd, sub_cmd, total, idx as u8, chunk)?);
        }
        Ok(out)
    }

    pub fn as_bytes(&self) -> &[u8; REPORT_SIZE] {
        &self.bytes
    }

    pub fn parse_response(raw: &[u8], expected_cmd: Command) -> Result<(u8, Vec<u8>), ProtocolError> {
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
        Ok((raw[2], raw[HEADER_SIZE..HEADER_SIZE + payload_len.min(CHUNK_SIZE)].to_vec()))
    }
}

pub trait Transport {
    fn send_feature_report(&mut self, data: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError>;
    fn get_feature_report(&mut self, buf: &mut [u8; REPORT_SIZE]) -> Result<usize, ProtocolError>;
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
