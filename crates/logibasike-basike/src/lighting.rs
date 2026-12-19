//! RGB lighting modes and capability metadata from `Dev/kb/KB.ini`.

use serde::{Deserialize, Serialize};

pub const BRIGHTNESS_HW: [u8; 6] = [0, 4, 8, 16, 20, 24];
pub const MAX_SPEED: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum LedDirection {
    Right = 0,
    Left = 1,
    Up = 2,
    Down = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum LedEffect {
    FixedOn = 1,
    Respire = 2,
    Rainbow = 3,
    FlashAway = 4,
    Raindrops = 5,
    RainbowWheel = 15,
    RipplesShining = 7,
    StarsTwinkle = 8,
    ShadowDisappear = 9,
    RetroSnake = 10,
    NeonStream = 11,
    Reaction = 12,
    SineWave = 13,
    RetinueScanning = 14,
    RotatingWindmill = 17,
    ColorfulWaterfall = 16,
    Blossoming = 18,
    RotatingStorm = 20,
    SelfDefine = 19,
    Off = 0,
}

impl LedEffect {
    pub const fn hw_id(self) -> u8 {
        self as u8
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::FixedOn => "Single Color",
            Self::Respire => "Respire",
            Self::Rainbow => "Rainbow",
            Self::FlashAway => "Flash Away",
            Self::Raindrops => "Raindrops",
            Self::RainbowWheel => "Rainbow Wheel",
            Self::RipplesShining => "Explode Away",
            Self::StarsTwinkle => "Stars Twinkle",
            Self::ShadowDisappear => "Shadow Disappear",
            Self::RetroSnake => "Retro Snake",
            Self::NeonStream => "Neon Stream",
            Self::Reaction => "Reaction",
            Self::SineWave => "Sine Wave",
            Self::RetinueScanning => "Retinue Scanning",
            Self::RotatingWindmill => "Rotating Windmill",
            Self::ColorfulWaterfall => "Colorful Waterfall",
            Self::Blossoming => "Blossoming",
            Self::RotatingStorm => "Rotating Storm",
            Self::SelfDefine => "Self-define",
            Self::Off => "Off",
        }
    }
}

/// 2-byte per-effect slot stored at `Cfg[0x53 + hw_id * 2]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectEntry {
    pub effect: LedEffect,
    /// UI brightness level `0..=5` (mapped via `BRIGHTNESS_HW`).
    pub brightness: u8,
    /// Speed index `0..=4` (encoded in high nibble).
    pub speed: u8,
    /// Palette color index `0..=15` (encoded in low nibble; `0` = random when enabled).
    pub color_index: u8,
    pub random_color: bool,
}

impl EffectEntry {
    pub fn encode(&self) -> (u8, u8) {
        let b_idx = (self.brightness as usize).min(BRIGHTNESS_HW.len() - 1);
        let speed = self.speed.min(MAX_SPEED);
        let color = if self.random_color { 7 } else { self.color_index & 0x0f };
        (BRIGHTNESS_HW[b_idx], (speed << 4) | color)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedConfig {
    pub effect: LedEffect,
    pub brightness: u8,
    pub speed: u8,
    pub direction: LedDirection,
    pub random_color: bool,
    pub color_index: u8,
    pub color: Rgb,
}

impl LedConfig {
    pub fn as_entry(&self) -> EffectEntry {
        EffectEntry {
            effect: self.effect,
            brightness: self.brightness,
            speed: self.speed,
            color_index: self.color_index,
            random_color: self.random_color,
        }
    }

    /// Compact payload for `Command::SetLed` (`0x04`).
    pub fn to_payload(&self) -> [u8; 8] {
        let (bri, spd_col) = self.as_entry().encode();
        [
            self.effect.hw_id(),
            bri,
            spd_col,
            self.direction as u8,
            u8::from(self.random_color),
            self.color.r,
            self.color.g,
            self.color.b,
        ]
    }
}

impl Default for LedConfig {
    fn default() -> Self {
        Self {
            effect: LedEffect::RetroSnake,
            brightness: 5,
            speed: 2,
            direction: LedDirection::Right,
            random_color: true,
            color_index: 0,
            color: Rgb::new(10, 147, 255),
        }
    }
}
