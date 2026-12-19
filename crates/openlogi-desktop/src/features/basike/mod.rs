pub mod view;

// Aba isolada do teclado Basike BA-KEY391 no LogiBasike.
//
// Mantida fora de `openlogi-hidpp` para manter conflitos mínimos ao
// sincronizar correções do repositório oficial do OpenLogi.

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::keymap::{FN1_DEFAULTS, KEYS};
use logibasike_basike::{
    BasikeKeyboard, ConnectionKind, LedConfig, LedEffect, PowerState, ProtocolError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BasikeSection {
    #[default]
    Rgb,
    Screen,
    Keys,
    Macros,
}

/// Estado local da aba Basike dentro do app desktop.
#[derive(Debug, Clone)]
pub struct BasikePanelState {
    pub active_section: BasikeSection,
    pub connection: Option<ConnectionKind>,
    pub power: Option<PowerState>,
    pub led: LedConfig,
    pub key_count: usize,
    pub fn1_count: usize,
    pub status_message: String,
}

impl Default for BasikePanelState {
    fn default() -> Self {
        Self {
            active_section: BasikeSection::Rgb,
            connection: None,
            power: None,
            led: LedConfig::default(),
            key_count: KEYS.len(),
            fn1_count: FN1_DEFAULTS.len(),
            status_message: "Clique em Detectar para ler o Basike BA-KEY391.".to_string(),
        }
    }
}

impl BasikePanelState {
    pub fn available_effects() -> &'static [LedEffect] {
        &[
            LedEffect::FixedOn,
            LedEffect::Respire,
            LedEffect::Rainbow,
            LedEffect::FlashAway,
            LedEffect::Raindrops,
            LedEffect::RainbowWheel,
            LedEffect::RipplesShining,
            LedEffect::StarsTwinkle,
            LedEffect::ShadowDisappear,
            LedEffect::RetroSnake,
            LedEffect::NeonStream,
            LedEffect::Reaction,
            LedEffect::SineWave,
            LedEffect::RetinueScanning,
            LedEffect::RotatingWindmill,
            LedEffect::ColorfulWaterfall,
            LedEffect::Blossoming,
            LedEffect::RotatingStorm,
            LedEffect::SelfDefine,
            LedEffect::Off,
        ]
    }

    pub fn can_upload_screen(&self) -> bool {
        self.connection == Some(ConnectionKind::Wired)
    }

    /// Tenta abrir o teclado (cabo 258a:019d ou dongle 258a:0150) e ler o status.
    pub fn refresh_device(&mut self) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        self.connection = Some(conn);
        self.power = kb.get_power().ok();
        self.status_message = match conn {
            ConnectionKind::Wired => "Conectado via USB (RGB, tela, teclas e macros)".to_string(),
            ConnectionKind::Wireless24G => {
                "Conectado via 2.4 GHz (upload de imagem na tela requer cabo USB)".to_string()
            }
        };
        Ok(())
    }

    /// Aplica o efeito RGB atual no teclado.
    pub fn apply_led(&mut self) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.set_led(&self.led)?;
        self.status_message = format!("RGB atualizado: {}", self.led.effect.label());
        Ok(())
    }

    /// Envia uma cor sólida ao vivo para o teclado via USB (CMD 0x08).
    pub fn apply_live_color(&mut self) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.set_live_solid_color(self.led.color)?;
        self.status_message = format!(
            "Cor aplicada: #{:02x}{:02x}{:02x}",
            self.led.color.r, self.led.color.g, self.led.color.b
        );
        Ok(())
    }

    /// Envia um frame RGB565 Big-Endian (240x135) para a telinha TFT (somente cabo USB).
    pub fn upload_screen_frame(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.send_screen_frame(rgb565_be)?;
        self.status_message = "Frame enviado para a telinha TFT.".to_string();
        Ok(())
    }
}
