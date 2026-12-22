//! A foto do teclado: onde fica cada tecla e que cor a prévia do RGB mostra.

use std::f32::consts::{PI, TAU};

use logibasike_basike::keymap::KeyDescriptor;
use logibasike_basike::{LedConfig, LedEffect};

pub const PHOTO_WIDTH: f32 = 660.0;
pub const PHOTO_HEIGHT: f32 = 224.0;

/// Os retângulos do `KB.ini` estão na escala da foto original.
const SCALE_X: f32 = 0.936;
const SCALE_Y: f32 = 0.915;
const OFFSET_Y: f32 = 2.0;
/// Lado mínimo de uma área clicável.
const MIN_SIDE: f32 = 10.0;

const PALETTE: [u32; 7] = [
    0x00ef_4444,
    0x00f9_7316,
    0x00ea_b308,
    0x0022_c55e,
    0x0006_b6d4,
    0x003b_82f6,
    0x00a8_55f7,
];

/// Onde uma tecla aparece na foto, em pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub is_knob: bool,
}

/// O giratório não tem retângulo próprio no `KB.ini`.
pub fn is_knob(key: &KeyDescriptor) -> bool {
    key.label.eq_ignore_ascii_case("wheel") || key.led_index == 90
}

pub fn spot(key: &KeyDescriptor) -> Spot {
    let (x1, y1, x2, y2) = key.rect;
    if is_knob(key) || (x2 == 0 && y2 == 0) {
        return Spot {
            left: 593.0,
            top: 17.0,
            width: 38.0,
            height: 38.0,
            is_knob: true,
        };
    }
    Spot {
        left: f32::from(x1) * SCALE_X,
        top: OFFSET_Y + f32::from(y1) * SCALE_Y,
        width: (f32::from(x2.saturating_sub(x1)) * SCALE_X).max(MIN_SIDE),
        height: (f32::from(y2.saturating_sub(y1)) * SCALE_Y).max(MIN_SIDE),
        is_knob: false,
    }
}

/// A cor (RRGGBBAA) da tecla `index` de `count`, `time` segundos animação adentro.
pub fn key_color(led: LedConfig, key: &KeyDescriptor, index: u8, count: u8, time: f32) -> u32 {
    use LedEffect as E;

    if led.effect == E::Off {
        return 0x0909_0bcc;
    }
    let (x1, y1, x2, y2) = key.rect;
    let x = f32::midpoint(f32::from(x1), f32::from(x2));
    let y = f32::midpoint(f32::from(y1), f32::from(y2));
    let dx = x - 340.0;
    let dy = (y - 115.0) * 2.2;
    let distance = dx.hypot(dy);
    let position = f32::from(index);
    let count = f32::from(count);

    let lit = match led.effect {
        E::Respire => 0.12 + 0.88 * wave(time * 1.4),
        E::StarsTwinkle => {
            let seed = noise(index, 0x9e37_79b1);
            let phase = wave(seed * 47.0 + time * (1.4 + seed * 2.2));
            if phase > 0.76 {
                (phase - 0.76) / 0.24
            } else {
                0.04
            }
        }
        E::Raindrops => {
            let column = to_index(x / 34.0);
            let start = noise(column, 0x85eb_ca77) * 310.0;
            let speed = 95.0 + noise(column, 0xc2b2_ae3d) * 110.0;
            let drop = (time * speed + start).rem_euclid(280.0) - 25.0;
            fade(drop - y, 58.0, 0.04)
        }
        E::FlashAway if (y - 142.0).abs() < 11.0 => {
            let front = (time * 220.0) % 380.0;
            fade((dx.abs() - front).abs(), 65.0, 0.05)
        }
        E::FlashAway => 0.05,
        // Uma única tecla acende e apaga por vez.
        E::Reaction => {
            let active = ((time * 2.0).floor() * 17.0 + 5.0) % count;
            if (position - active).abs() < 0.5 {
                1.0 - (time * 2.0).fract() * 0.7
            } else {
                0.04
            }
        }
        // Anéis concêntricos em todas as direções.
        E::RipplesShining => wave(distance / 36.0 - time * 2.6).powf(2.2),
        E::RetroSnake => {
            let head = (time * 18.0) % count;
            fade((position - head).rem_euclid(count), 12.0, 0.05)
        }
        E::SineWave => {
            let crest = 115.0 + 52.0 * (x / 58.0 - time * 2.0).sin();
            fade((y - crest).abs(), 32.0, 0.06)
        }
        _ => 1.0,
    };

    let rgb = match led.effect {
        // Gira em torno do centro.
        E::RainbowWheel => palette((dy.atan2(dx) + PI + time * 1.4) / TAU * 7.0),
        // As cores se expandem a partir do centro.
        E::RotatingWindmill => palette(distance / 58.0 - time * 1.8),
        E::ColorfulWaterfall => palette(f32::from(y1) / 30.0 - time * 2.0),
        // Onda horizontal de arco-íris.
        E::NeonStream => palette(f32::from(x1) / 96.0 - time * 1.6),
        // Todas as teclas com a mesma cor, trocando juntas.
        E::Rainbow => palette(time * 0.9),
        // A cor "Arco-íris" pinta as teclas acesas sem mudar o efeito.
        _ if led.random_color => palette(position + (time * 0.8).floor()),
        _ => u32::from_be_bytes([0, led.color.r, led.color.g, led.color.b]),
    };

    let brightness = (30.0 + f32::from(led.brightness) * 26.0).min(170.0);
    let alpha = to_index((brightness * lit.clamp(0.0, 1.0)).round());
    (rgb << 8) | u32::from(alpha)
}

/// Um seno entre 0 e 1.
fn wave(angle: f32) -> f32 {
    angle.sin() * 0.5 + 0.5
}

/// De 1, na distância zero, até 0 em `reach`; fora disso, `dark`.
fn fade(distance: f32, reach: f32, dark: f32) -> f32 {
    if (0.0..reach).contains(&distance) {
        1.0 - distance / reach
    } else {
        dark
    }
}

/// Um valor entre 0 e 1, sempre o mesmo para a mesma `seed`.
fn noise(seed: u8, multiplier: u32) -> f32 {
    let [high, low, ..] = (u32::from(seed) + 1).wrapping_mul(multiplier).to_be_bytes();
    f32::from(u16::from_be_bytes([high, low])) / f32::from(u16::MAX)
}

fn palette(position: f32) -> u32 {
    let index = usize::from(to_index(position.rem_euclid(7.0)));
    PALETTE[index % PALETTE.len()]
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the cast saturates, and every caller passes a value from 0 to 255"
)]
fn to_index(value: f32) -> u8 {
    value as u8
}

#[cfg(test)]
mod tests {
    use logibasike_basike::keymap::KEYS;

    use super::*;

    const EFFECTS: &[LedEffect] = super::super::BasikePanelState::available_effects();

    fn frame(led: LedConfig, time: f32) -> Vec<u32> {
        (0u8..)
            .zip(KEYS)
            .map(|(index, key)| key_color(led, key, index, 88, time))
            .collect()
    }

    #[test]
    fn every_key_stays_inside_the_photo() {
        for key in KEYS {
            let spot = spot(key);
            assert!(
                spot.left >= 0.0 && spot.left + spot.width <= PHOTO_WIDTH,
                "{key:?}"
            );
            assert!(
                spot.top >= 0.0 && spot.top + spot.height <= PHOTO_HEIGHT,
                "{key:?}"
            );
        }
    }

    #[test]
    fn a_fixed_color_shows_the_chosen_color_and_brightness() {
        let mut led = LedConfig {
            effect: LedEffect::FixedOn,
            random_color: false,
            brightness: 5,
            ..LedConfig::default()
        };
        let rgb = u32::from_be_bytes([0, led.color.r, led.color.g, led.color.b]);
        assert!(
            frame(led, 3.0)
                .iter()
                .all(|&color| color == (rgb << 8) | 0xa0)
        );
        led.brightness = 0;
        assert!(
            frame(led, 3.0)
                .iter()
                .all(|&color| color == (rgb << 8) | 0x1e)
        );
    }

    #[test]
    fn only_the_still_effects_stand_still() {
        for &effect in EFFECTS {
            let led = LedConfig {
                effect,
                random_color: false,
                ..LedConfig::default()
            };
            let still = matches!(effect, LedEffect::FixedOn | LedEffect::Off);
            let moved = [0.7, 1.9, 3.3]
                .iter()
                .any(|&time| frame(led, time) != frame(led, 0.0));
            assert_eq!(moved, !still, "{effect:?}");
        }
    }
}
