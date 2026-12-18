//! Exact `Cfg[]` binary layout verified from `FillCfg_LowDaly` (`0x49b4b0..0x49b698` in `OemDrv.exe`).

use crate::lighting::{EffectEntry, LedDirection};

/// Minimum length required to hold all 19 effect slots (`0x53 + 31 * 2`).
pub const CFG_MIN_SIZE: usize = 0x96;

/// Offsets verified directly from `FillCfg_LowDaly`.
pub const OFF_DEBOUNCE_A: usize = 0x02;
pub const OFF_DEBOUNCE_B: usize = 0x03;
pub const OFF_RESERVED_ZERO: usize = 0x05;
pub const OFF_LED_DIRECTION: usize = 0x06;
pub const OFF_TAP_LOW_DELAY: usize = 0x08;
pub const OFF_SLEEP_INDEX: usize = 0x09;
pub const OFF_EXTRA_FLAG_BIT0: usize = 0x0b;
pub const OFF_ACTIVE_EFFECT_ID: usize = 0x21;
pub const OFF_ACTIVE_BRIGHTNESS: usize = 0x22;
pub const OFF_ACTIVE_SPEED_COLOR: usize = 0x23;
pub const OFF_EFFECT_TABLE_BASE: usize = 0x53;

#[derive(Debug, Clone)]
pub struct DeviceConfigBlock {
    pub bytes: [u8; CFG_MIN_SIZE],
}

impl Default for DeviceConfigBlock {
    fn default() -> Self {
        Self {
            bytes: [0u8; CFG_MIN_SIZE],
        }
    }
}

impl DeviceConfigBlock {
    pub fn set_debounce(&mut self, value: u8) {
        self.bytes[OFF_DEBOUNCE_A] = value;
        self.bytes[OFF_DEBOUNCE_B] = value;
    }

    pub fn set_tap_low_delay(&mut self, value: u8) {
        self.bytes[OFF_TAP_LOW_DELAY] = value;
    }

    pub fn set_sleep_index(&mut self, sleep_index: u8) {
        self.bytes[OFF_SLEEP_INDEX] = sleep_index;
    }

    pub fn set_extra_flag(&mut self, enabled: bool) {
        self.bytes[OFF_EXTRA_FLAG_BIT0] = u8::from(enabled);
    }

    /// Writes an effect entry into `Cfg[0x53 + hw_id * 2]` and optionally marks it active.
    pub fn apply_effect(
        &mut self,
        entry: EffectEntry,
        direction: LedDirection,
        set_active: bool,
    ) {
        self.bytes[OFF_RESERVED_ZERO] = 0;
        let hw = entry.effect.hw_id();
        let (bri, spd_col) = entry.encode();
        let table_off = OFF_EFFECT_TABLE_BASE + (hw as usize) * 2;
        if table_off + 1 < self.bytes.len() {
            self.bytes[table_off] = bri;
            self.bytes[table_off + 1] = spd_col;
        }
        if set_active {
            self.bytes[OFF_ACTIVE_EFFECT_ID] = hw;
            self.bytes[OFF_ACTIVE_BRIGHTNESS] = bri;
            self.bytes[OFF_ACTIVE_SPEED_COLOR] = spd_col;
            self.bytes[OFF_LED_DIRECTION] = direction as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::LedEffect;

    #[test]
    fn encodes_fillcfg_offsets() {
        let mut cfg = DeviceConfigBlock::default();
        cfg.set_debounce(4);
        cfg.set_sleep_index(2);
        cfg.apply_effect(
            EffectEntry {
                effect: LedEffect::FixedOn,
                brightness: 5,
                speed: 3,
                color_index: 7,
                random_color: false,
            },
            LedDirection::Left,
            true,
        );
        assert_eq!(cfg.bytes[0x02], 4);
        assert_eq!(cfg.bytes[0x03], 4);
        assert_eq!(cfg.bytes[0x06], 1);
        assert_eq!(cfg.bytes[0x09], 2);
        assert_eq!(cfg.bytes[0x21], 1);
        assert_eq!(cfg.bytes[0x22], 24);
        assert_eq!(cfg.bytes[0x23], 0x37);
        assert_eq!(cfg.bytes[0x53 + 2], 24);
        assert_eq!(cfg.bytes[0x53 + 3], 0x37);
    }
}
