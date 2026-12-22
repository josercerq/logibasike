//! Isolated protocol and device crate for the **Basike BA-KEY391** keyboard
//! (internal OEM model `Ba-YEK391`, BeiYing / BYCOMBO4 `IC2481` firmware).
//!
//! Designed to live at `crates/logibasike-basike/` inside a fork of OpenLogi
//! with zero coupling to `openlogi-hidpp` (Logitech HID++).
//!
//! `KeyboardLink`, `LedConfig`, `LedEffect`, `Rgb` and `MacroEvent` also travel
//! between the app and the agent, so they are append-only: see
//! `crates/openlogi-ipc/AGENTS.md`.

pub mod device;
#[expect(
    clippy::unreadable_literal,
    reason = "codes copied verbatim from the vendor's KB.ini"
)]
pub mod keymap;
pub mod lighting;
pub mod protocol;
pub mod screen;

#[cfg(feature = "hid")]
pub mod hid_transport;

/// USB Vendor ID (Sinowealth / BeiYing OEM).
pub const VID: u16 = 0x258a;

/// USB Product ID when connected over a wired USB cable.
pub const PID_WIRED: u16 = 0x019d;

/// USB Product ID when connected through the 2.4 GHz wireless receiver.
pub const PID_WIRELESS: u16 = 0x0150;

/// Device signature (`Psd`) from `Dev/kb/KB.ini`.
pub const DEVICE_PSD: [u8; 6] = [6, 0, 0, 0, 0, 51];

/// TFT screen resolution in pixels (`siScreen` in `KB.ini`).
pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 135;

/// Default wireless idle sleep timeout in seconds (`SleepTime` in `KB.ini`).
pub const DEFAULT_SLEEP_SECS: u16 = 180;

#[must_use]
pub const fn is_supported_usb_id(vid: u16, pid: u16) -> bool {
    vid == VID && (pid == PID_WIRED || pid == PID_WIRELESS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KeyboardLink {
    Wired,
    Wireless24G,
}

impl KeyboardLink {
    #[must_use]
    pub const fn from_pid(pid: u16) -> Option<Self> {
        match pid {
            PID_WIRED => Some(Self::Wired),
            PID_WIRELESS => Some(Self::Wireless24G),
            _ => None,
        }
    }
}

pub use device::{BasikeKeyboard, MacroEvent};
pub use lighting::{EffectEntry, LedConfig, LedEffect, Rgb};
pub use protocol::{
    CHUNK_SIZE, Command, HEADER_SIZE, Packet, ProtocolError, REPORT_ID, REPORT_SIZE, Transport,
};
pub use screen::{SCREEN_FRAME_BYTES, encode_rgb565_be};
