//! What crosses the wire for the Basike BA-KEY391 keyboard.
//!
//! The keyboard speaks its own protocol, not HID++, so it has no
//! [`DeviceRoute`](openlogi_core::hid::DeviceRoute) and shares none of the
//! device calls: one method, [`Agent::basike`](crate::Agent::basike), carries
//! every [`BasikeCommand`].

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tarpc::context::{self, Context};
use thiserror::Error;

pub use logibasike_basike::{KeyboardLink, LedConfig, MacroEvent, Rgb};

/// How long one command may take. A screen upload needs about ten seconds, and
/// waits for any command already running on the keyboard.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

/// The request context for [`Agent::basike`](crate::Agent::basike). tarpc's
/// default deadline would give up in the middle of a screen upload.
#[must_use]
pub fn basike_context() -> Context {
    let mut ctx = context::current();
    ctx.deadline = Instant::now() + COMMAND_TIMEOUT;
    ctx
}

/// One operation on the keyboard. Append-only: bincode encodes the variant
/// index (`crates/openlogi-ipc/AGENTS.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BasikeCommand {
    /// Only find out how the keyboard is connected.
    Detect,
    /// Store a lighting effect and make it the active one.
    SetLighting(LedConfig),
    /// Show a color at once, without storing it.
    ShowColor(Rgb),
    /// Replace the whole key map: 128 slots of 4 bytes.
    SetKeymap(Vec<u8>),
    /// Store a macro.
    SetMacro {
        /// The name kept on the keyboard.
        name: String,
        /// The key presses and releases, in order.
        events: Vec<MacroEvent>,
    },
    /// Set the clock on the screen.
    SetClock(BasikeClock),
    /// Show an image: one full frame of big-endian RGB565.
    UploadScreen(Vec<u8>),
}

/// A local date and time for the keyboard's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasikeClock {
    /// Full year, such as 2026.
    pub year: u16,
    /// Month, from 1.
    pub month: u8,
    /// Day of the month, from 1.
    pub day: u8,
    /// Hour, 0 to 23.
    pub hour: u8,
    /// Minute.
    pub minute: u8,
    /// Second.
    pub second: u8,
    /// Day of the week, 0 being Sunday.
    pub weekday: u8,
}

/// Why a [`BasikeCommand`] was not carried out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum BasikeError {
    /// The keyboard is on its 2.4 GHz receiver, which accepts no settings.
    #[error("conecte o cabo USB: pelo dongle 2.4 GHz o teclado não aceita configurações")]
    WiredRequired,
    /// Anything else, already worded for display.
    #[error("{0}")]
    Failed(String),
    /// No agent answered. Produced by the client, never by the agent.
    #[error("o serviço em segundo plano (openlogi-agent) não respondeu; tente de novo")]
    AgentUnavailable,
}
