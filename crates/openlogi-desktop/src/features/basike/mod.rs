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


/// Mapa de teclas padrão ABNT2 (512 bytes = 128 slots × 4 bytes, trailer 0x5a 0xa5),
/// extraído diretamente da captura USB real do Basike BA-KEY391.
pub const DEFAULT_KEYMAP_512: [u8; 512] = [
    0x00, 0x00, 0x00, 0x29, 0x00, 0x00, 0x00, 0x35, 0x00, 0x00, 0x00, 0x2b, 0x00, 0x00, 0x00, 0x39,
    0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1e,
    0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x64, 0x00, 0x08, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x3a, 0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00, 0x1a, 0x00, 0x00, 0x00, 0x16,
    0x00, 0x00, 0x00, 0x1d, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3b, 0x00, 0x00, 0x00, 0x20,
    0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00, 0x1b, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x3c, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x00, 0x15, 0x00, 0x00, 0x00, 0x09,
    0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3d, 0x00, 0x00, 0x00, 0x22,
    0x00, 0x00, 0x00, 0x17, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x19, 0x00, 0x00, 0x00, 0x2c,
    0x00, 0x00, 0x00, 0x3e, 0x00, 0x00, 0x00, 0x23, 0x00, 0x00, 0x00, 0x1c, 0x00, 0x00, 0x00, 0x0b,
    0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x24,
    0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x0d, 0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x25, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x0e,
    0x00, 0x00, 0x00, 0x10, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x41, 0x00, 0x00, 0x00, 0x26,
    0x00, 0x00, 0x00, 0x12, 0x00, 0x00, 0x00, 0x0f, 0x00, 0x00, 0x00, 0x36, 0x0d, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x42, 0x00, 0x00, 0x00, 0x27, 0x00, 0x00, 0x00, 0x13, 0x00, 0x00, 0x00, 0x33,
    0x00, 0x00, 0x00, 0x37, 0x00, 0x00, 0x00, 0x38, 0x00, 0x00, 0x00, 0x43, 0x00, 0x00, 0x00, 0x2d,
    0x00, 0x00, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x34, 0x00, 0x00, 0x00, 0x87, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x44, 0x00, 0x00, 0x00, 0x2e, 0x00, 0x00, 0x00, 0x30, 0x00, 0x00, 0x00, 0x31,
    0x00, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00, 0x00, 0x44, 0x00, 0x00, 0x00, 0x2a,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x52, 0x00, 0x00, 0x00, 0x51,
    0x00, 0x00, 0x00, 0x4c, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x4d, 0x00, 0x00, 0x00, 0x49,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4f, 0x07, 0x00, 0x00, 0x0d, 0x00, 0x00, 0x00, 0x53,
    0x00, 0x00, 0x00, 0x5f, 0x00, 0x00, 0x00, 0x5c, 0x00, 0x00, 0x00, 0x59, 0x00, 0x00, 0x00, 0x62,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x54, 0x00, 0x00, 0x00, 0x60, 0x00, 0x00, 0x00, 0x5d,
    0x00, 0x00, 0x00, 0x5a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x55,
    0x00, 0x00, 0x00, 0x61, 0x00, 0x00, 0x00, 0x5e, 0x00, 0x00, 0x00, 0x5b, 0x00, 0x00, 0x00, 0x63,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x56, 0x00, 0x00, 0x00, 0x57, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x58, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5a, 0xa5,
];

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
pub struct BasikeMacro {
    pub id: u8,
    pub name: String,
    pub events: Vec<(u16, bool, u8)>,
}

#[derive(Debug, Clone)]
pub struct BasikePanelState {
    pub active_section: BasikeSection,
    pub connection: Option<ConnectionKind>,
    pub power: Option<PowerState>,
    pub led: LedConfig,
    pub key_count: usize,
    pub fn1_count: usize,
    pub status_message: String,
    pub keymap: [u8; 512],
    pub macro_events: Vec<(u16, bool, u8)>,
    pub macro_delay_ms: u16,
    pub macros: Vec<BasikeMacro>,
    pub active_macro_idx: usize,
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
            keymap: DEFAULT_KEYMAP_512,
            macro_events: Vec::new(),
            macro_delay_ms: 50,
            macros: vec![
                BasikeMacro { id: 1, name: "Macro 1".to_string(), events: Vec::new() },
                BasikeMacro { id: 2, name: "Macro 2".to_string(), events: Vec::new() },
            ],
            active_macro_idx: 0,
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

    /// Sincroniza a hora atual do Linux na telinha TFT do teclado (cmd 0x0b).
    pub fn sync_screen_clock_now(&mut self) -> Result<(), ProtocolError> {
        let out = std::process::Command::new("date")
            .arg("+%Y %m %d %H %M %S %u")
            .output()
            .map_err(|e| ProtocolError::Io(e.to_string()))?;
        let s = String::from_utf8_lossy(&out.stdout);
        let nums: Vec<u32> = s
            .split_whitespace()
            .filter_map(|p| p.parse::<u32>().ok())
            .collect();
        if nums.len() != 7 {
            return Err(ProtocolError::Io("nao foi possivel ler a data do sistema".into()));
        }
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.sync_screen_clock(
            nums[0] as u16,
            nums[1] as u8,
            nums[2] as u8,
            nums[3] as u8,
            nums[4] as u8,
            nums[5] as u8,
            (nums[6] % 7) as u8,
        )?;
        self.status_message = format!(
            "Relógio da telinha sincronizado: {:02}/{:02}/{} {:02}:{:02}:{:02}",
            nums[2], nums[1], nums[0], nums[3], nums[4], nums[5]
        );
        Ok(())
    }

    /// Envia um frame RGB565 BE (240x135) usando o protocolo real capturado (0x0d + 0x0c).
    pub fn upload_screen_frame_captured(&mut self, rgb565_be: &[u8]) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.send_screen_frame_captured(rgb565_be)?;
        self.status_message = "Imagem enviada para a telinha TFT!".to_string();
        Ok(())
    }

    /// Gera e envia um gradiente de teste 240x135 RGB565 BE para validar a telinha.
    pub fn upload_test_gradient_to_screen(&mut self) -> Result<(), ProtocolError> {
        let mut buf = Vec::with_capacity(240 * 135 * 2);
        for y in 0..135usize {
            for x in 0..240usize {
                let r = ((x * 31) / 239) as u16;
                let g = ((y * 63) / 134) as u16;
                let b = (((239 - x) * 31) / 239) as u16;
                let px = (r << 11) | (g << 5) | b;
                buf.push((px >> 8) as u8);
                buf.push((px & 0xff) as u8);
            }
        }
        self.upload_screen_frame_captured(&buf)
    }

    /// Grava uma macro no teclado via USB (cmd 0x05).
    pub fn upload_macro(&mut self, name: &str, events: &[(u16, bool, u8)]) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.set_macro_data(name, events)?;
        self.status_message = format!("Macro '{name}' enviada para o teclado!");
        Ok(())
    }

    /// Grava um mapa de teclas completo (512 bytes, cmd 0x03).
    pub fn apply_keymap(&mut self, slots: &[u8; 512]) -> Result<(), ProtocolError> {
        let transport = HidapiTransport::open_first()?;
        let conn = transport.connection;
        let mut kb = BasikeKeyboard::new(transport, conn);
        kb.set_keymap(slots)?;
        self.status_message = "Mapa de teclas atualizado na memória do teclado!".to_string();
        Ok(())
    }

    /// Remapeia um slot específico (0..126) com 4 bytes [flag, tipo, extra, hid_usage]
    /// e grava imediatamente na memória interna (cmd 0x03).
    pub fn remap_key_slot(&mut self, slot: usize, entry: [u8; 4], desc: &str) -> Result<(), ProtocolError> {
        if slot >= 127 {
            return Err(ProtocolError::Io(format!("slot inválido: {slot}")));
        }
        let off = slot * 4;
        let old = [
            self.keymap[off],
            self.keymap[off + 1],
            self.keymap[off + 2],
            self.keymap[off + 3],
        ];
        self.keymap[off..off + 4].copy_from_slice(&entry);
        self.keymap[510] = 0x5a;
        self.keymap[511] = 0xa5;
        let km = self.keymap;
        if let Err(err) = self.apply_keymap(&km) {
            self.keymap[off..off + 4].copy_from_slice(&old);
            return Err(err);
        }
        self.status_message = format!("Slot {slot} → {desc}");
        Ok(())
    }

    /// Restaura o mapa de teclas padrão ABNT2 na memória do teclado.
    pub fn reset_keymap_default(&mut self) -> Result<(), ProtocolError> {
        self.keymap = DEFAULT_KEYMAP_512;
        let km = self.keymap;
        self.apply_keymap(&km)?;
        self.status_message = "Mapa de teclas padrão ABNT2 restaurado!".to_string();
        Ok(())
    }

    /// Abre o seletor nativo de arquivos (KDE/zenity), converte PNG/JPG/WebP/BMP/GIF
    /// em Rust puro (crate `image`) para 240×135 RGB565 Big-Endian e envia via USB.
    pub fn upload_image_from_picker(&mut self) -> Result<(), ProtocolError> {
        let home_dir = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let picked = std::process::Command::new("distrobox-host-exec")
            .args([
                "kdialog",
                "--getopenfilename",
                &home_dir,
                "*.png *.jpg *.jpeg *.webp *.bmp *.gif | Imagens (PNG, JPG, WebP, BMP, GIF)",
            ])
            .output()
            .or_else(|_| {
                std::process::Command::new("kdialog")
                    .args([
                        "--getopenfilename",
                        &home_dir,
                        "*.png *.jpg *.jpeg *.webp *.bmp *.gif | Imagens (PNG, JPG, WebP, BMP, GIF)",
                    ])
                    .output()
            })
            .or_else(|_| {
                std::process::Command::new("zenity")
                    .args(["--file-selection", "--title=Escolher imagem para a telinha"])
                    .output()
            })
            .map_err(|e| ProtocolError::Io(format!("seletor de arquivos indisponível: {e}")))?;

        if !picked.status.success() {
            self.status_message = "Seleção cancelada.".to_string();
            return Ok(());
        }
        let img_path = String::from_utf8_lossy(&picked.stdout).trim().to_string();
        if img_path.is_empty() {
            return Ok(());
        }

        // Conversão 100% nativa em Rust (sem depender de Python/ffmpeg)
        let decoded = image::open(&img_path)
            .map_err(|e| ProtocolError::Io(format!("erro ao abrir imagem: {e}")))?;
        let fitted = decoded
            .resize_to_fill(240, 135, image::imageops::FilterType::Lanczos3)
            .to_rgb8();

        let mut frame = Vec::with_capacity(240 * 135 * 2);
        for px in fitted.pixels() {
            let [r, g, b] = px.0;
            let rgb565: u16 = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
            frame.push((rgb565 >> 8) as u8);
            frame.push((rgb565 & 0xff) as u8);
        }

        self.upload_screen_frame_captured(&frame)?;
        self.status_message = format!(
            "Imagem enviada para a telinha: {}",
            std::path::Path::new(&img_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&img_path)
        );
        Ok(())
    }

    /// Restaura apenas um slot específico para o valor de DEFAULT_KEYMAP_512.
    pub fn reset_single_key_slot(&mut self, slot: usize, label: &str) -> Result<(), ProtocolError> {
        if slot >= 127 {
            return Err(ProtocolError::Io(format!("slot inválido: {slot}")));
        }
        let off = slot * 4;
        let entry = [
            DEFAULT_KEYMAP_512[off],
            DEFAULT_KEYMAP_512[off + 1],
            DEFAULT_KEYMAP_512[off + 2],
            DEFAULT_KEYMAP_512[off + 3],
        ];
        self.remap_key_slot(slot, entry, label)
    }

    /// Abre uma caixa de texto nativa do KDE para renomear a macro ativa.
    pub fn rename_active_macro(&mut self) -> Result<(), ProtocolError> {
        let current = self
            .macros
            .get(self.active_macro_idx)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "Macro".to_string());
        let out = std::process::Command::new("distrobox-host-exec")
            .args(["kdialog", "--title", "Renomear macro", "--inputbox", "Novo nome da macro:", &current])
            .output()
            .or_else(|_| {
                std::process::Command::new("kdialog")
                    .args(["--title", "Renomear macro", "--inputbox", "Novo nome da macro:", &current])
                    .output()
            })
            .map_err(|e| ProtocolError::Io(format!("kdialog indisponível: {e}")))?;
        if !out.status.success() {
            return Ok(());
        }
        let new_name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !new_name.is_empty() {
            if let Some(m) = self.macros.get_mut(self.active_macro_idx) {
                m.name = new_name.clone();
                self.status_message = format!("Macro renomeada para \"{new_name}\".");
            }
        }
        Ok(())
    }
}
