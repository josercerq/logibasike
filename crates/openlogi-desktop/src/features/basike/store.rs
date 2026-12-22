//! O que o app lembra do Basike entre uma execução e outra.
//!
//! O protocolo grava o mapa de teclas inteiro de uma vez e só sabemos ler de
//! volta a primeira metade, então os remapeamentos já feitos precisam ficar salvos aqui: sem isso, o
//! primeiro remapeamento depois de reabrir o app apagaria os anteriores.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use atomic_write_file::AtomicWriteFile;
use serde::{Deserialize, Serialize};

use super::{BasikeMacro, BasikePanelState, DEFAULT_KEYMAP_512, KEY_SLOTS, MACRO_ENTRY};

const FILE_NAME: &str = "basike.json";

#[derive(Serialize, Deserialize)]
struct Saved {
    /// Só os slots diferentes de [`DEFAULT_KEYMAP_512`].
    remaps: BTreeMap<usize, [u8; 4]>,
    macros: Vec<BasikeMacro>,
}

pub fn default_path() -> io::Result<PathBuf> {
    let dir = openlogi_core::paths::config_dir().map_err(io::Error::other)?;
    Ok(dir.join(FILE_NAME))
}

/// Carrega o arquivo sobre `state`. Um arquivo ilegível é guardado ao lado, com
/// final `.bad`, para o próximo salvamento não destruí-lo.
pub fn load(path: &Path, state: &mut BasikePanelState) -> io::Result<()> {
    let json = match std::fs::read(path) {
        Ok(json) => json,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let saved: Saved = match serde_json::from_slice(&json) {
        Ok(saved) => saved,
        Err(error) => {
            std::fs::rename(path, path.with_extension("json.bad"))?;
            return Err(error.into());
        }
    };
    for (slot, entry) in saved.remaps {
        // Versões antigas salvavam o número da macro no lugar das repetições.
        let entry = match entry {
            [0x03, 0x01, _, 0x00] => MACRO_ENTRY,
            entry => entry,
        };
        if let Some(keymap) = state.keymap_with(slot, entry) {
            state.keymap = keymap;
        }
    }
    if !saved.macros.is_empty() {
        state.macros = saved.macros;
    }
    Ok(())
}

pub fn save(path: &Path, state: &BasikePanelState) -> io::Result<()> {
    let remaps = (0..KEY_SLOTS)
        .filter_map(|slot| {
            let range = slot * 4..slot * 4 + 4;
            let entry: [u8; 4] = state.keymap[range.clone()].try_into().ok()?;
            (entry != DEFAULT_KEYMAP_512[range]).then_some((slot, entry))
        })
        .collect();
    let json = serde_json::to_vec_pretty(&Saved {
        remaps,
        macros: state.macros.clone(),
    })?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = AtomicWriteFile::open(path)?;
    file.write_all(&json)?;
    file.commit()
}

#[cfg(test)]
mod tests {
    use logibasike_basike::MacroEvent;

    use super::*;

    #[test]
    fn remaps_and_macros_survive_a_restart() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("novo").join(FILE_NAME);
        let mut state = BasikePanelState::default();
        state.keymap = state.keymap_with(9, [0, 0, 0, 0x05]).expect("slot 9");
        state.macros[1].name = "Saudação".to_string();
        state.macros[1].events.push(MacroEvent {
            delay_ms: 250,
            is_up: true,
            hid_usage: 4,
        });
        save(&path, &state).expect("save");

        let mut restarted = BasikePanelState::default();
        load(&path, &mut restarted).expect("load");
        assert_eq!(restarted.keymap, state.keymap);
        assert_eq!(restarted.macros, state.macros);
    }

    #[test]
    fn a_macro_key_saved_with_the_macro_number_plays_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, r#"{"remaps":{"34":[3,1,3,0]},"macros":[]}"#).expect("write");
        let mut state = BasikePanelState::default();
        load(&path, &mut state).expect("load");
        assert_eq!(state.keymap[34 * 4..35 * 4], MACRO_ENTRY);
    }

    #[test]
    fn first_run_starts_from_the_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut state = BasikePanelState::default();
        load(&dir.path().join(FILE_NAME), &mut state).expect("missing file is fine");
        assert_eq!(state.keymap, DEFAULT_KEYMAP_512);
    }

    #[test]
    fn an_unreadable_file_is_kept_aside() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, "{ quebrado").expect("write");
        load(&path, &mut BasikePanelState::default()).expect_err("invalid JSON");
        assert!(!path.exists());
        assert!(dir.path().join("basike.json.bad").exists());
    }
}
