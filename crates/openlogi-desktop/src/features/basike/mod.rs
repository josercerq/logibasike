//! Aba isolada do teclado Basike BA-KEY391 no LogiBasike.
//!
//! Mantida fora de `openlogi-hidpp` para manter conflitos mínimos ao
//! sincronizar correções do repositório oficial do OpenLogi.
//!
//! O teclado é do `openlogi-agent`, como todos os dispositivos: aqui só se pede.
//! [`io`] prepara os comandos que dependem de arquivos ou da hora, [`store`] tem
//! o que fica salvo no computador, [`preview`] a foto com as teclas e as cores, e
//! [`view`] a interface.

mod io;
mod preview;
mod store;
#[expect(
    clippy::unreadable_literal,
    reason = "the literals are RRGGBB and RRGGBBAA colors"
)]
pub mod view;

use logibasike_basike::keymap::{DEFAULT_KEYMAP, Keymap, macro_entry};
use logibasike_basike::{KeyboardLink, LedConfig, LedEffect, MacroEvent};
use serde::{Deserialize, Serialize};

/// Slots que guardam teclas; o último (127) termina no trailer `0x5a 0xa5`.
const KEY_SLOTS: usize = 127;
const MAX_MACROS: u8 = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasikeMacro {
    pub id: u8,
    pub name: String,
    pub events: Vec<MacroEvent>,
}

/// Estado local da aba Basike dentro do app desktop.
#[derive(Debug, Clone)]
pub struct BasikePanelState {
    pub connection: Option<KeyboardLink>,
    pub led: LedConfig,
    pub status_message: String,
    /// Último mapa gravado no teclado por este app.
    pub keymap: Keymap,
    pub macro_delay_ms: u16,
    pub macros: Vec<BasikeMacro>,
    pub active_macro_idx: usize,
}

impl Default for BasikePanelState {
    fn default() -> Self {
        Self {
            connection: None,
            led: LedConfig::default(),
            status_message: "Clique em Detectar para ler o Basike BA-KEY391.".to_string(),
            keymap: DEFAULT_KEYMAP,
            macro_delay_ms: 50,
            macros: vec![BasikeMacro::empty(1), BasikeMacro::empty(2)],
            active_macro_idx: 0,
        }
    }
}

impl BasikeMacro {
    fn empty(id: u8) -> Self {
        Self {
            id,
            name: format!("Macro {id}"),
            events: Vec::new(),
        }
    }
}

impl BasikePanelState {
    pub const fn available_effects() -> &'static [LedEffect] {
        &[
            LedEffect::FixedOn,
            LedEffect::Respire,
            LedEffect::Rainbow,
            LedEffect::FlashAway,
            LedEffect::Raindrops,
            LedEffect::RainbowWheel,
            LedEffect::RipplesShining,
            LedEffect::StarsTwinkle,
            LedEffect::RetroSnake,
            LedEffect::NeonStream,
            LedEffect::Reaction,
            LedEffect::SineWave,
            LedEffect::RotatingWindmill,
            LedEffect::ColorfulWaterfall,
            LedEffect::Off,
        ]
    }

    pub fn can_upload_screen(&self) -> bool {
        self.connection == Some(KeyboardLink::Wired)
    }

    /// O mapa atual com um slot trocado, ou `None` se o slot não guarda tecla.
    fn keymap_with(&self, slot: usize, entry: [u8; 4]) -> Option<Keymap> {
        if slot >= KEY_SLOTS {
            return None;
        }
        let mut keymap = self.keymap;
        keymap[slot * 4..slot * 4 + 4].copy_from_slice(&entry);
        Some(keymap)
    }

    /// Menor id livre na lista de macros.
    fn next_macro_id(&self) -> Option<u8> {
        (1..=MAX_MACROS).find(|&id| self.macros.iter().all(|m| m.id != id))
    }
}

/// Toca a macro gravada no teclado.
const MACRO_ENTRY: [u8; 4] = macro_entry(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_f12_sends_f12() {
        assert_eq!(DEFAULT_KEYMAP[78 * 4..78 * 4 + 4], [0, 0, 0, 0x45]);
        assert_eq!(DEFAULT_KEYMAP[510..], [0x5a, 0xa5]);
    }

    #[test]
    fn remapping_a_key_keeps_the_earlier_remaps_and_the_trailer() {
        let mut state = BasikePanelState::default();
        state.keymap = state.keymap_with(9, [0, 0, 0, 0x05]).expect("slot 9");
        state.keymap = state.keymap_with(126, [0, 0, 0, 0x06]).expect("slot 126");
        assert_eq!(state.keymap[36..40], [0, 0, 0, 0x05]);
        assert_eq!(state.keymap[510..], [0x5a, 0xa5]);
        assert!(state.keymap_with(127, [0; 4]).is_none());
    }

    #[test]
    fn a_new_macro_takes_the_lowest_free_id() {
        let mut state = BasikePanelState::default();
        assert_eq!(state.next_macro_id(), Some(3));
        state.macros.remove(0);
        assert_eq!(state.next_macro_id(), Some(1));
    }
}
