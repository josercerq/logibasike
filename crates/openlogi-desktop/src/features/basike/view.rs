use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use gpui::{
    AppContext as _, Context, Entity, Image, ImageFormat, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, PathPromptOptions, Render, StatefulInteractiveElement, Styled,
    StyledImage, Window, div, img, prelude::FluentBuilder as _, px, rgb, rgba,
};
use gpui_kit::component::{
    Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex,
    input::InputState,
    v_flex,
};
use logibasike_basike::keymap::{FN1_DEFAULTS, KEYS};
use logibasike_basike::{KeyboardLink, MacroEvent};
use openlogi_ipc::{BasikeCommand, BasikeError};
use tokio::sync::oneshot;

use super::{
    BasikeMacro, BasikePanelState, DEFAULT_KEYMAP_512, Keymap, MAX_MACROS, io, macro_entry, store,
};
use crate::app::AppView;
use crate::services::ipc::RunBasike;
use crate::state::AppState;
use crate::ui::components::{control_input, save_cancel_footer};

/// Limite do nome de uma macro: o protocolo guarda o tamanho, em bytes, num único byte.
const MAX_MACRO_NAME_CHARS: usize = 32;

/// A foto do teclado, embutida no binário.
fn basike_image() -> Arc<Image> {
    static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("keyimg.png").to_vec(),
        ))
    });
    IMAGE.clone()
}

/// Card do Basike BA-KEY391 na galeria  (abre na mesma janela).
pub fn basike_gallery_card(view: Entity<AppView>) -> impl IntoElement {
    let open_view = view.clone();
    v_flex()
        .id("basike-gallery-card")
        .w(px(380.))
        .h(px(292.))
        .p(px(16.))
        .justify_between()
        .rounded_xl()
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xe4e4e7))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(0x2563eb)).bg(rgb(0xf8faff)))
        .on_click(move |_, _, cx| {
            open_view.update(cx, |this, cx| {
                this.open_basike(cx);
            });
        })
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x64748b))
                        .child("USB / 2.4 GHz"),
                )
                .child(div().text_xs().text_color(rgb(0x2563eb)).child("Basike")),
        )
        .child(
            h_flex()
                .w_full()
                .flex_1()
                .items_center()
                .justify_center()
                .child(
                    img(basike_image())
                        .w(px(310.))
                        .h(px(136.))
                        .object_fit(ObjectFit::Contain),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x18181b))
                        .child("Basike BA-KEY391"),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(2.))
                        .rounded_md()
                        .bg(rgb(0xf1f5f9))
                        .text_xs()
                        .text_color(rgb(0x475569))
                        .child("Teclado"),
                ),
        )
}

/// Linha do Basike BA-KEY391 no modo Lista da galeria `Dispositivos`.
pub fn basike_list_row(view: Entity<AppView>) -> impl IntoElement {
    let open_view = view.clone();
    h_flex()
        .id("basike-list-row")
        .w_full()
        .min_h(px(88.))
        .px(px(24.))
        .py(px(12.))
        .items_center()
        .justify_between()
        .rounded_xl()
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xe4e4e7))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(0x2563eb)).bg(rgb(0xf8faff)))
        .on_click(move |_, _, cx| {
            open_view.update(cx, |this, cx| {
                this.open_basike(cx);
            });
        })
        .child(
            h_flex()
                .items_center()
                .gap(px(20.))
                .child(
                    img(basike_image())
                        .w(px(110.))
                        .h(px(56.))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    v_flex()
                        .gap(px(4.))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(0x18181b))
                                        .child("Basike BA-KEY391"),
                                )
                                .child(
                                    div()
                                        .px(px(8.))
                                        .py(px(2.))
                                        .rounded_md()
                                        .bg(rgb(0xf1f5f9))
                                        .text_xs()
                                        .text_color(rgb(0x475569))
                                        .child("Teclado"),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x64748b))
                                .child("USB / 2.4 GHz · Driver isolado Basike"),
                        ),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x2563eb))
                .child("Configurar"),
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum BasikeTab {
    #[default]
    Keys,
    Rgb,
    Screen,
    Macros,
    Device,
}

pub struct BasikeView {
    state: BasikePanelState,
    tab: BasikeTab,
    selected_key: Option<usize>,
    app_view: Entity<AppView>,
    /// Onde o estado fica salvo; `None` se não houver pasta de configuração.
    store_path: Option<PathBuf>,
    /// Uma operação no teclado por vez.
    busy: bool,
}

fn describe_keymap_entry(entry: [u8; 4]) -> String {
    match entry {
        [0, 0, 0, 0] => "Desativada".to_string(),
        [0x03, 0x01, id, 0] => format!("Macro #{id}"),
        [0x07, 0, 0, 0xcd] => "Play / Pause".to_string(),
        [0x07, 0, 0, 0xe2] => "Mudo".to_string(),
        [0x07, 0, 0, 0xb5] => "Próxima faixa".to_string(),
        [0x07, 0, 0, 0xb6] => "Faixa anterior".to_string(),
        [0x07, 0, 0, 0xe9] => "Volume +".to_string(),
        [0x07, 0, 0, 0xea] => "Volume -".to_string(),
        [0x07, 0, 0, 0x0d] => "Knob (padrão)".to_string(),
        [0, 0x01, 0, 0] => "LCtrl".to_string(),
        [0, 0x02, 0, 0] => "LShift".to_string(),
        [0, 0x04, 0, 0] => "LAlt".to_string(),
        [0, 0x08, 0, 0] => "Win".to_string(),
        [0, 0x20, 0, 0] => "RShift".to_string(),
        [0, 0x40, 0, 0] => "AltGr".to_string(),
        [0, 0, 0, u] => match u {
            0x04 => "A",
            0x05 => "B",
            0x06 => "C",
            0x07 => "D",
            0x08 => "E",
            0x09 => "F",
            0x0a => "G",
            0x0b => "H",
            0x0c => "I",
            0x0d => "J",
            0x0e => "K",
            0x0f => "L",
            0x10 => "M",
            0x11 => "N",
            0x12 => "O",
            0x13 => "P",
            0x14 => "Q",
            0x15 => "R",
            0x16 => "S",
            0x17 => "T",
            0x18 => "U",
            0x19 => "V",
            0x1a => "W",
            0x1b => "X",
            0x1c => "Y",
            0x1d => "Z",
            0x1e => "1",
            0x1f => "2",
            0x20 => "3",
            0x21 => "4",
            0x22 => "5",
            0x23 => "6",
            0x24 => "7",
            0x25 => "8",
            0x26 => "9",
            0x27 => "0",
            0x28 => "Enter",
            0x29 => "Esc",
            0x2a => "Backspace",
            0x2b => "Tab",
            0x2c => "Espaço",
            0x2d => "-",
            0x2e => "=",
            0x2f => "´ / `",
            0x30 => "[ / {",
            0x31 => "] / }",
            0x33 => "Ç",
            0x34 => "~ / ^",
            0x35 => "' / \"",
            0x36 => ",",
            0x37 => ".",
            0x38 => "; / :",
            0x39 => "CapsLock",
            0x3a => "F1",
            0x3b => "F2",
            0x3c => "F3",
            0x3d => "F4",
            0x3e => "F5",
            0x3f => "F6",
            0x40 => "F7",
            0x41 => "F8",
            0x42 => "F9",
            0x43 => "F10",
            0x44 => "F11",
            0x45 => "F12",
            0x49 => "Insert",
            0x4a => "Home",
            0x4b => "PgUp",
            0x4c => "Delete",
            0x4d => "End",
            0x4e => "PgDn",
            0x4f => "→",
            0x50 => "←",
            0x51 => "↓",
            0x52 => "↑",
            0x64 => "\\ / |",
            0x87 => "/ ? (K56)",
            _ => return format!("HID 0x{u:02x}"),
        }
        .to_string(),
        _ => format!(
            "{:02x} {:02x} {:02x} {:02x}",
            entry[0], entry[1], entry[2], entry[3]
        ),
    }
}

fn rgb_anim_time(speed: u8) -> f32 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    let t = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    let mult = match speed {
        0 => 0.45,
        1 => 0.75,
        2 => 1.15,
        3 => 1.75,
        _ => 2.5,
    };
    t * mult
}

impl BasikeView {
    pub fn new(app_view: Entity<AppView>) -> Self {
        let mut state = BasikePanelState::default();
        let store_path = store::default_path()
            .inspect_err(|error| tracing::warn!(%error, "no directory for the Basike settings"))
            .ok();
        if let Some(path) = &store_path
            && let Err(error) = store::load(path, &mut state)
        {
            tracing::warn!(%error, "could not load the Basike settings");
            state.status_message = format!("Não deu para ler as configurações salvas: {error}");
        }
        Self {
            state,
            tab: BasikeTab::Keys,
            selected_key: None,
            app_view,
            store_path,
            busy: false,
        }
    }

    /// Pede ao agent o comando que `prepare` monta fora da thread da interface e
    /// aplica o resultado em `done`, que devolve a mensagem de sucesso.
    fn run<T: Send + 'static>(
        &mut self,
        starting: &str,
        prepare: impl FnOnce() -> Result<(BasikeCommand, T), BasikeError> + Send + 'static,
        done: impl FnOnce(&mut Self, KeyboardLink, T) -> String + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        if self.busy {
            self.state.status_message = "Aguarde a operação atual terminar.".to_string();
            return;
        }
        let Some(agent) = AppState::try_read(cx).map(AppState::ipc_sender) else {
            self.state.status_message = format!("Erro: {}", BasikeError::AgentUnavailable);
            return;
        };
        self.busy = true;
        self.state.status_message = starting.to_string();
        let task = cx.background_executor().spawn(async move {
            let (command, value) = prepare()?;
            let (reply, answer) = oneshot::channel();
            agent
                .send(RunBasike { command, reply }.into())
                .map_err(|_| BasikeError::AgentUnavailable)?;
            let link = answer.await.map_err(|_| BasikeError::AgentUnavailable)??;
            Ok((link, value))
        });
        cx.spawn(async move |this, cx| {
            let result: Result<_, BasikeError> = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.state.status_message = match result {
                    Ok((link, value)) => done(this, link, value),
                    Err(error) => format!("Erro: {error}"),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// [`Self::run`] para um comando que já está pronto.
    fn send(
        &mut self,
        starting: &str,
        command: BasikeCommand,
        done: impl FnOnce(&mut Self, KeyboardLink) -> String + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run(
            starting,
            move || Ok((command, ())),
            |this, link, ()| done(this, link),
            cx,
        );
    }

    /// Salva o estado e devolve `message`, ou o motivo de não ter salvado.
    fn saved(&self, message: String) -> String {
        let Some(path) = &self.store_path else {
            return format!("{message} (não salvo no computador)");
        };
        match store::save(path, &self.state) {
            Ok(()) => message,
            Err(error) => {
                tracing::warn!(%error, "could not save the Basike settings");
                format!("{message} (não foi possível salvar no computador: {error})")
            }
        }
    }

    fn detect(&mut self, cx: &mut Context<Self>) {
        if !self.busy {
            self.state.connection = None;
        }
        self.send(
            "Procurando o teclado…",
            BasikeCommand::Detect,
            |this, connection| {
                this.state.connection = Some(connection);
                match connection {
                    KeyboardLink::Wired => "Conectado via USB (RGB, tela, teclas e macros)",
                    KeyboardLink::Wireless24G => {
                        "Conectado via 2.4 GHz. Para mudar qualquer configuração, conecte o cabo USB."
                    }
                }
                .to_string()
            },
            cx,
        );
    }

    /// Grava o mapa inteiro; ele só vira o atual (e é salvo) se o teclado aceitar.
    fn write_keymap(&mut self, keymap: &Keymap, message: String, cx: &mut Context<Self>) {
        let keymap = *keymap;
        self.send(
            "Gravando o mapa de teclas…",
            BasikeCommand::SetKeymap(keymap.to_vec()),
            move |this, _| {
                this.state.keymap = keymap;
                this.saved(message)
            },
            cx,
        );
    }

    fn remap_slot(&mut self, slot: usize, entry: [u8; 4], label: &str, cx: &mut Context<Self>) {
        if let Some(keymap) = self.state.keymap_with(slot, entry) {
            self.write_keymap(&keymap, format!("Slot {slot} → {label}"), cx);
        }
    }

    fn show_live_color(&mut self, cx: &mut Context<Self>) {
        let color = self.state.led.color;
        self.send(
            "Enviando a cor…",
            BasikeCommand::ShowColor(color),
            move |_, _| {
                format!(
                    "Cor aplicada: #{:02x}{:02x}{:02x}",
                    color.r, color.g, color.b
                )
            },
            cx,
        );
    }

    fn write_active_macro(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.state.macros.get(self.state.active_macro_idx).cloned() else {
            return;
        };
        if entry.events.is_empty() {
            self.state.status_message = "Adicione pelo menos 1 tecla antes de gravar.".to_string();
            cx.notify();
            return;
        }
        let message = format!("Macro \"{}\" enviada para o teclado!", entry.name);
        self.send(
            "Gravando a macro…",
            BasikeCommand::SetMacro {
                name: entry.name,
                events: entry.events,
            },
            move |_, _| message,
            cx,
        );
    }

    /// Abre o seletor de arquivos do sistema (portal XDG, que também atende o Flatpak).
    fn pick_screen_image(cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await;
            this.update(cx, |this, cx| {
                let path = match picked {
                    Ok(Ok(Some(paths))) => paths.into_iter().next(),
                    Ok(Err(error)) => {
                        this.state.status_message =
                            format!("Seletor de arquivos indisponível: {error}");
                        cx.notify();
                        return;
                    }
                    Ok(Ok(None)) | Err(_) => None,
                };
                let Some(path) = path else {
                    this.state.status_message = "Seleção cancelada.".to_string();
                    cx.notify();
                    return;
                };
                let name = path.file_name().unwrap_or_default().display().to_string();
                this.run(
                    "Enviando a imagem…",
                    move || Ok((io::screen_image(&path)?, ())),
                    move |_, _, ()| format!("Imagem enviada para a telinha: {name}"),
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    fn add_macro(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(id) = self.state.next_macro_id() else {
            self.state.status_message = format!("Limite de {MAX_MACROS} macros atingido.");
            return;
        };
        self.state.macros.push(BasikeMacro::empty(id));
        self.state.active_macro_idx = self.state.macros.len() - 1;
        self.state.status_message = self.saved(format!("Macro #{id} criada."));
    }

    fn delete_active_macro(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let index = self.state.active_macro_idx;
        if self.state.macros.len() <= 1 {
            self.state.status_message = "Mantenha pelo menos 1 macro na lista.".to_string();
            return;
        }
        let Some(entry) = self.state.macros.get(index) else {
            return;
        };
        let bound = self.state.keys_bound_to_macro(entry.id);
        if !bound.is_empty() {
            self.state.status_message = format!(
                "\"{}\" ainda está vinculada a: {}. Restaure essas teclas antes de apagar.",
                entry.name,
                bound.join(", ")
            );
            return;
        }
        let removed = self.state.macros.remove(index);
        self.state.active_macro_idx = index.min(self.state.macros.len() - 1);
        self.state.status_message = self.saved(format!("Macro \"{}\" apagada.", removed.name));
    }

    fn edit_active_macro(
        &mut self,
        edit: impl FnOnce(&mut Vec<MacroEvent>),
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let Some(entry) = self.state.macros.get_mut(self.state.active_macro_idx) else {
            return;
        };
        edit(&mut entry.events);
        let message = format!("\"{}\": {} eventos", entry.name, entry.events.len());
        self.state.status_message = self.saved(message);
    }

    fn rename_macro(&mut self, id: u8, name: &str, cx: &mut Context<Self>) {
        let name: String = name.trim().chars().take(MAX_MACRO_NAME_CHARS).collect();
        let Some(entry) = self.state.macros.iter_mut().find(|m| m.id == id) else {
            return;
        };
        if name.is_empty() {
            return;
        }
        entry.name.clone_from(&name);
        self.state.status_message = self.saved(format!("Macro renomeada para \"{name}\"."));
        cx.notify();
    }

    fn open_rename_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.state.macros.get(self.state.active_macro_idx) else {
            return;
        };
        let id = entry.id;
        let current = entry.name.clone();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(current, window, cx);
            input
        });
        let view = cx.entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            input.update(cx, |input, cx| input.focus(window, cx));
            let input = input.clone();
            let view = view.clone();
            dialog
                .w(px(420.))
                .title("Renomear macro")
                .child(control_input(&input))
                .footer(save_cancel_footer())
                .on_ok(move |_, _, cx| {
                    let name = input.read(cx).value().to_string();
                    view.update(cx, |this, cx| this.rename_macro(id, &name, cx));
                    true
                })
        });
    }

    fn connection_badge_text(&self) -> &'static str {
        match self.state.connection {
            Some(KeyboardLink::Wired) => "USB",
            Some(KeyboardLink::Wireless24G) => "2.4 GHz",
            None => "Não detectado",
        }
    }

    fn connection_detail_text(&self) -> &'static str {
        match self.state.connection {
            Some(KeyboardLink::Wired) => "Cabo USB (258a:019d)",
            Some(KeyboardLink::Wireless24G) => "Dongle 2.4 GHz (258a:0150)",
            None => "Clique em Detectar teclado",
        }
    }

    fn sidebar_item(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        tab: BasikeTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.tab == tab;
        let bg = if active { 0xeef4ff } else { 0xffffff };
        let fg = if active { 0x2563eb } else { 0x3f3f46 };

        h_flex()
            .id(id)
            .w_full()
            .px(px(12.))
            .py(px(9.))
            .gap(px(10.))
            .items_center()
            .rounded_lg()
            .bg(rgb(bg))
            .text_sm()
            .text_color(rgb(fg))
            .cursor_pointer()
            .hover(move |s| {
                if active {
                    s.bg(rgb(0xeef4ff))
                } else {
                    s.bg(rgb(0xf4f4f5))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                cx.notify();
            }))
            .child(Icon::new(icon).small().text_color(rgb(fg)))
            .child(label)
    }

    fn card(title: &'static str, icon: IconName) -> gpui::Div {
        v_flex()
            .w_full()
            .min_w_0()
            .p(px(18.))
            .gap(px(12.))
            .rounded_xl()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(0xe4e4e7))
            .shadow_sm()
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .child(Icon::new(icon).small().text_color(rgb(0x52525b)))
                    .child(div().text_sm().text_color(rgb(0x18181b)).child(title)),
            )
    }

    fn render_keys_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const DISP_W: f32 = 660.0;
        const DISP_H: f32 = 224.0;
        const OX: f32 = 0.0;
        const OY: f32 = 2.0;
        const SX: f32 = 0.936;
        const SY: f32 = 0.915;

        // As 5 trocas personalizadas do Windows já ficam destacadas em verde,
        // além de qualquer tecla diferente do mapa carregado inicialmente.
        let win_modified_labels: [&str; 5] = ["Insert", "PgUp", "PgDn", "/", "K56"];

        let mut overlay = div()
            .relative()
            .w(px(DISP_W))
            .h(px(DISP_H))
            .flex_shrink_0()
            .child(
                img(basike_image())
                    .w(px(DISP_W))
                    .h(px(DISP_H))
                    .object_fit(ObjectFit::Fill),
            );

        for (idx, k) in KEYS.iter().enumerate() {
            let (x1, y1, x2, y2) = k.rect;
            let is_knob = k.label.eq_ignore_ascii_case("wheel") || k.led_index == 90;
            let selected = self.selected_key == Some(idx);

            let slot_off = (k.led_index as usize) * 4;
            let changed_now = slot_off + 4 <= 510
                && self.state.keymap[slot_off..slot_off + 4]
                    != DEFAULT_KEYMAP_512[slot_off..slot_off + 4];
            let is_modified = changed_now || win_modified_labels.contains(&k.label);

            let (left, top, w, h, round_full) = if is_knob || (x2 == 0 && y2 == 0) {
                (593.0, 17.0, 38.0, 38.0, true)
            } else {
                (
                    OX + (x1 as f32) * SX,
                    OY + (y1 as f32) * SY,
                    ((x2.saturating_sub(x1)) as f32) * SX,
                    ((y2.saturating_sub(y1)) as f32) * SY,
                    false,
                )
            };

            let (bg_col, bd_col) = if selected {
                (rgba(0x16a34a55), rgb(0x16a34a))
            } else if is_modified {
                (rgba(0x2563eb88), rgb(0x1d4ed8))
            } else {
                (rgba(0x2563eb1e), rgba(0x2563eb66))
            };

            let mut spot = div()
                .id(("basike-hotspot", idx))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(w.max(10.0)))
                .h(px(h.max(10.0)))
                .border_1()
                .border_color(bd_col)
                .bg(bg_col)
                .cursor_pointer()
                .hover(move |s| {
                    if selected {
                        s.bg(rgba(0x16a34a66)).border_color(rgb(0x15803d))
                    } else if is_modified {
                        s.bg(rgba(0x2563eb99)).border_color(rgb(0x1e40af))
                    } else {
                        s.bg(rgba(0x2563eb33)).border_color(rgb(0x2563eb))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_key = if this.selected_key == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                    cx.notify();
                }));

            if round_full {
                spot = spot.rounded_full();
            } else {
                spot = spot.rounded_sm();
            }
            overlay = overlay.child(spot);
        }

        // Legenda compacta das cores
        let legend = h_flex()
            .gap(px(14.))
            .items_center()
            .text_xs()
            .text_color(rgb(0x64748b))
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(
                        div()
                            .w(px(10.))
                            .h(px(10.))
                            .rounded_sm()
                            .bg(rgba(0x2563eb2a))
                            .border_1()
                            .border_color(rgba(0x2563eb88)),
                    )
                    .child("Padrão"),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(
                        div()
                            .w(px(10.))
                            .h(px(10.))
                            .rounded_sm()
                            .bg(rgba(0x2563eb88))
                            .border_1()
                            .border_color(rgb(0x1d4ed8)),
                    )
                    .child("Modificada"),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(
                        div()
                            .w(px(10.))
                            .h(px(10.))
                            .rounded_sm()
                            .bg(rgba(0x16a34a55))
                            .border_1()
                            .border_color(rgb(0x16a34a)),
                    )
                    .child("Selecionada"),
            );

        // Menu inferior em layout ABNT2 — abre ao selecionar qualquer tecla
        let picker: Option<gpui::AnyElement> =
            self.selected_key.and_then(|i| KEYS.get(i)).map(|k| {
                let slot = k.led_index as usize;
                let key_row = |id_prefix: &'static str, items: &[(&'static str, [u8; 4])]| {
                    let mut row = h_flex().w_full().flex_wrap().gap(px(4.));
                    for (j, &(lbl, entry)) in items.iter().enumerate() {
                        row = row.child(
                            div()
                                .id((id_prefix, j))
                                .px(px(7.))
                                .py(px(4.))
                                .rounded_sm()
                                .bg(rgb(0xf4f4f5))
                                .border_1()
                                .border_color(rgb(0xe4e4e7))
                                .text_xs()
                                .text_color(rgb(0x18181b))
                                .cursor_pointer()
                                .hover(|s| {
                                    s.bg(rgb(0x2563eb))
                                        .text_color(rgb(0xffffff))
                                        .border_color(rgb(0x2563eb))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remap_slot(slot, entry, lbl, cx);
                                }))
                                .child(lbl),
                        );
                    }
                    row
                };

                let r1: &[(&str, [u8; 4])] = &[
                    ("Esc", [0, 0, 0, 0x29]),
                    ("F1", [0, 0, 0, 0x3a]),
                    ("F2", [0, 0, 0, 0x3b]),
                    ("F3", [0, 0, 0, 0x3c]),
                    ("F4", [0, 0, 0, 0x3d]),
                    ("F5", [0, 0, 0, 0x3e]),
                    ("F6", [0, 0, 0, 0x3f]),
                    ("F7", [0, 0, 0, 0x40]),
                    ("F8", [0, 0, 0, 0x41]),
                    ("F9", [0, 0, 0, 0x42]),
                    ("F10", [0, 0, 0, 0x43]),
                    ("F11", [0, 0, 0, 0x44]),
                    ("F12", [0, 0, 0, 0x45]),
                    ("Del", [0, 0, 0, 0x4c]),
                    ("Ins", [0, 0, 0, 0x49]),
                    ("Home", [0, 0, 0, 0x4a]),
                    ("End", [0, 0, 0, 0x4d]),
                ];
                let r2: &[(&str, [u8; 4])] = &[
                    ("'", [0, 0, 0, 0x35]),
                    ("1", [0, 0, 0, 0x1e]),
                    ("2", [0, 0, 0, 0x1f]),
                    ("3", [0, 0, 0, 0x20]),
                    ("4", [0, 0, 0, 0x21]),
                    ("5", [0, 0, 0, 0x22]),
                    ("6", [0, 0, 0, 0x23]),
                    ("7", [0, 0, 0, 0x24]),
                    ("8", [0, 0, 0, 0x25]),
                    ("9", [0, 0, 0, 0x26]),
                    ("0", [0, 0, 0, 0x27]),
                    ("-", [0, 0, 0, 0x2d]),
                    ("=", [0, 0, 0, 0x2e]),
                    ("Bksp", [0, 0, 0, 0x2a]),
                    ("PgUp", [0, 0, 0, 0x4b]),
                ];
                let r3: &[(&str, [u8; 4])] = &[
                    ("Tab", [0, 0, 0, 0x2b]),
                    ("Q", [0, 0, 0, 0x14]),
                    ("W", [0, 0, 0, 0x1a]),
                    ("E", [0, 0, 0, 0x08]),
                    ("R", [0, 0, 0, 0x15]),
                    ("T", [0, 0, 0, 0x17]),
                    ("Y", [0, 0, 0, 0x1c]),
                    ("U", [0, 0, 0, 0x18]),
                    ("I", [0, 0, 0, 0x0c]),
                    ("O", [0, 0, 0, 0x12]),
                    ("P", [0, 0, 0, 0x13]),
                    ("´", [0, 0, 0, 0x2f]),
                    ("[", [0, 0, 0, 0x30]),
                    ("PgDn", [0, 0, 0, 0x4e]),
                ];
                let r4: &[(&str, [u8; 4])] = &[
                    ("Caps", [0, 0, 0, 0x39]),
                    ("A", [0, 0, 0, 0x04]),
                    ("S", [0, 0, 0, 0x16]),
                    ("D", [0, 0, 0, 0x07]),
                    ("F", [0, 0, 0, 0x09]),
                    ("G", [0, 0, 0, 0x0a]),
                    ("H", [0, 0, 0, 0x0b]),
                    ("J", [0, 0, 0, 0x0d]),
                    ("K", [0, 0, 0, 0x0e]),
                    ("L", [0, 0, 0, 0x0f]),
                    ("Ç", [0, 0, 0, 0x33]),
                    ("~", [0, 0, 0, 0x34]),
                    ("]", [0, 0, 0, 0x31]),
                    ("Enter", [0, 0, 0, 0x28]),
                ];
                let r5: &[(&str, [u8; 4])] = &[
                    ("Shift", [0, 0x02, 0, 0]),
                    ("\\", [0, 0, 0, 0x64]),
                    ("Z", [0, 0, 0, 0x1d]),
                    ("X", [0, 0, 0, 0x1b]),
                    ("C", [0, 0, 0, 0x06]),
                    ("V", [0, 0, 0, 0x19]),
                    ("B", [0, 0, 0, 0x05]),
                    ("N", [0, 0, 0, 0x11]),
                    ("M", [0, 0, 0, 0x10]),
                    (",", [0, 0, 0, 0x36]),
                    (".", [0, 0, 0, 0x37]),
                    (";", [0, 0, 0, 0x38]),
                    ("/?", [0, 0, 0, 0x87]),
                    ("↑", [0, 0, 0, 0x52]),
                ];
                let r6: &[(&str, [u8; 4])] = &[
                    ("Ctrl", [0, 0x01, 0, 0]),
                    ("Win", [0, 0x08, 0, 0]),
                    ("Alt", [0, 0x04, 0, 0]),
                    ("Espaço", [0, 0, 0, 0x2c]),
                    ("AltGr", [0, 0x40, 0, 0]),
                    ("←", [0, 0, 0, 0x50]),
                    ("↓", [0, 0, 0, 0x51]),
                    ("→", [0, 0, 0, 0x4f]),
                    ("Play/Pause", [0x07, 0, 0, 0xcd]),
                    ("Mudo", [0x07, 0, 0, 0xe2]),
                    ("Próx.", [0x07, 0, 0, 0xb5]),
                    ("Ant.", [0x07, 0, 0, 0xb6]),
                    ("Desativar", [0, 0, 0, 0]),
                ];

                Self::card("Escolher nova função (ABNT2)", IconName::SquareTerminal)
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(5.))
                            .child(key_row("abnt-r1", r1))
                            .child(key_row("abnt-r2", r2))
                            .child(key_row("abnt-r3", r3))
                            .child(key_row("abnt-r4", r4))
                            .child(key_row("abnt-r5", r5))
                            .child(key_row("abnt-r6", r6))
                            .child({
                                let mut mac_row = h_flex()
                                    .w_full()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .pt(px(4.))
                                    .border_t_1()
                                    .border_color(rgb(0xf4f4f5))
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x64748b))
                                            .pr(px(4.))
                                            .child("Macros:"),
                                    );
                                for (mi, m) in self.state.macros.iter().enumerate() {
                                    let mid = m.id;
                                    let mlabel = format!("#{} {}", m.id, m.name);
                                    let mlabel_saved = mlabel.clone();
                                    mac_row = mac_row.child(
                                        div()
                                            .id(("abnt-mac", mi))
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded_sm()
                                            .bg(rgb(0xeff6ff))
                                            .border_1()
                                            .border_color(rgb(0x93c5fd))
                                            .text_xs()
                                            .text_color(rgb(0x1d4ed8))
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(0x2563eb))
                                                    .text_color(rgb(0xffffff))
                                                    .border_color(rgb(0x2563eb))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remap_slot(
                                                    slot,
                                                    macro_entry(mid),
                                                    &mlabel_saved,
                                                    cx,
                                                );
                                            }))
                                            .child(mlabel),
                                    );
                                }
                                mac_row
                            }),
                    )
                    .into_any_element()
            });

        v_flex()
            .w_full()
            .min_w_0()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(overlay)
            .child(legend)
            .when_some(picker, |el, p| {
                el.child(div().w_full().max_w(px(720.)).child(p))
            })
    }

    fn render_rgb_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut effects_wrap = h_flex().w_full().min_w_0().flex_wrap().gap(px(6.));
        for &eff in BasikePanelState::available_effects() {
            let active = self.state.led.effect == eff;
            let bg = if active { 0x2563eb } else { 0xf4f4f5 };
            let fg = if active { 0xffffff } else { 0x27272a };
            effects_wrap = effects_wrap.child(
                div()
                    .id(("basike-eff", eff.hw_id() as usize))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded_md()
                    .bg(rgb(bg))
                    .text_xs()
                    .text_color(rgb(fg))
                    .cursor_pointer()
                    .hover(move |s| {
                        if active {
                            s.bg(rgb(0x1d4ed8))
                        } else {
                            s.bg(rgb(0xe4e4e7))
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.led.effect = eff;
                        cx.notify();
                    }))
                    .child(eff.label()),
            );
        }

        let bri = self.state.led.brightness;
        let spd = self.state.led.speed;
        let active_label = self.state.led.effect.label();

        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(20.))
            .child({
                const DISP_W: f32 = 660.0;
                const DISP_H: f32 = 224.0;
                const OX: f32 = 0.0;
                const OY: f32 = 2.0;
                const SX: f32 = 0.936;
                const SY: f32 = 0.915;

                let _is_off = self.state.led.effect == logibasike_basike::LedEffect::Off;
                let is_rainbow = self.state.led.random_color;
                let base_r = self.state.led.color.r as u32;
                let base_g = self.state.led.color.g as u32;
                let base_b = self.state.led.color.b as u32;
                let alpha = (30 + (self.state.led.brightness as u32) * 26).min(170);

                let mut prev = div()
                    .id("basike-rgb-preview-kb")
                    .relative()
                    .w(px(DISP_W))
                    .h(px(DISP_H))
                    .flex_shrink_0()
                    .child(
                        img(basike_image())
                            .w(px(DISP_W))
                            .h(px(DISP_H))
                            .object_fit(ObjectFit::Fill),
                    );

                let palette: [u32; 7] = [
                    0xef4444, 0xf97316, 0xeab308, 0x22c55e, 0x06b6d4, 0x3b82f6, 0xa855f7,
                ];

                let t = rgb_anim_time(self.state.led.speed);

                for (ki, k) in KEYS.iter().enumerate() {
                    let (x1, y1, x2, y2) = k.rect;
                    let is_knob = k.label.eq_ignore_ascii_case("wheel") || k.led_index == 90;
                    if is_knob || (x2 == 0 && y2 == 0) {
                        continue;
                    }
                    let cx_k = (x1 as f32 + x2 as f32) * 0.5;
                    let cy_k = (y1 as f32 + y2 as f32) * 0.5;
                    let dx = cx_k - 340.0;
                    let dy = (cy_k - 115.0) * 2.2;
                    let dist = (dx * dx + dy * dy).sqrt();

                    use logibasike_basike::LedEffect as E;
                    let eff = self.state.led.effect;

                    let lit: f32 = match eff {
                        E::Off => 0.0,
                        E::FixedOn | E::Rainbow | E::RainbowWheel | E::ColorfulWaterfall | E::RotatingWindmill => 1.0,
                        E::Respire => 0.12 + 0.88 * ((t * 1.4).sin() * 0.5 + 0.5),
                        E::StarsTwinkle => {
                            let h = ((ki as u32).wrapping_mul(2654435761) ^ 0x9e3779b9) as f32 / u32::MAX as f32;
                            let spd = 1.4 + h * 2.2;
                            let phase = (h * 47.0 + t * spd).sin() * 0.5 + 0.5;
                            if phase > 0.76 { (phase - 0.76) / 0.24 } else { 0.04 }
                        }
                        E::Raindrops => {
                            let col = (cx_k / 34.0).floor() as u32;
                            let h = (col.wrapping_mul(2246822519) ^ 0x85ebca6b) as f32 / u32::MAX as f32;
                            let h2 = (col.wrapping_mul(3266489917) ^ 0xc2b2ae35) as f32 / u32::MAX as f32;
                            let drop_y = (t * (95.0 + h2 * 110.0) + h * 310.0).rem_euclid(280.0) - 25.0;
                            let d = drop_y - cy_k;
                            if (0.0..58.0).contains(&d) { 1.0 - d / 58.0 } else { 0.04 }
                        }
                        E::FlashAway => {
                            let same_row = (cy_k - 142.0).abs() < 11.0;
                            let rx = (t * 220.0) % 380.0;
                            let d = (dx.abs() - rx).abs();
                            if same_row && d < 65.0 { 1.0 - d / 65.0 } else { 0.05 }
                        }
                        E::Reaction => {
                            // Apenas uma única tecla acende e apaga por vez
                            let active_idx = ((t * 2.0) as usize * 17 + 5) % KEYS.len();
                            if ki == active_idx {
                                1.0 - (t * 2.0).fract() * 0.7
                            } else {
                                0.04
                            }
                        }
                        E::RipplesShining => {
                            // Explode Away: anéis concêntricos em todas as direções
                            ((dist / 36.0 - t * 2.6).sin() * 0.5 + 0.5).powf(2.2)
                        }
                        E::RetroSnake => {
                            let head = (t * 18.0) % (KEYS.len() as f32);
                            let delta = ((ki as f32) - head).rem_euclid(KEYS.len() as f32);
                            if delta < 12.0 { 1.0 - delta / 12.0 } else { 0.05 }
                        }
                        E::NeonStream => 1.0,
                        E::SineWave => {
                            let wave_y = 115.0 + 52.0 * (cx_k / 58.0 - t * 2.0).sin();
                            let d = (cy_k - wave_y).abs();
                            if d < 32.0 { 1.0 - d / 32.0 } else { 0.06 }
                        }
                        _ => 1.0,
                    };

                    let key_alpha = ((alpha as f32) * lit.clamp(0.0, 1.0)).round() as u32;
                    let color_hex = if eff == E::Off {
                        0x09090bcc
                    } else if eff == E::RainbowWheel {
                        // Gira radialmente em torno do centro
                        let angle = dy.atan2(dx) + std::f32::consts::PI + t * 1.4;
                        let pi = ((angle / (2.0 * std::f32::consts::PI)) * (palette.len() as f32))
                            .rem_euclid(palette.len() as f32) as usize;
                        (palette[pi] << 8) | key_alpha
                    } else if eff == E::RotatingWindmill {
                        // Cores mudando/expandindo a partir do centro do teclado
                        let pi = (((dist / 58.0) - t * 1.8).rem_euclid(palette.len() as f32)) as usize;
                        (palette[pi] << 8) | key_alpha
                    } else if eff == E::ColorfulWaterfall {
                        let pi = (((y1 as f32) / 30.0 - t * 2.0).rem_euclid(palette.len() as f32)) as usize;
                        (palette[pi] << 8) | key_alpha
                    } else if eff == E::NeonStream {
                        // Neon Stream: onda horizontal de arco-íris
                        let pi = (((x1 as f32) / 96.0 - t * 1.6).rem_euclid(palette.len() as f32)) as usize;
                        (palette[pi] << 8) | key_alpha
                    } else if eff == E::Rainbow {
                        // Rainbow: todas as teclas com a mesma cor, trocando juntas
                        let pi = ((t * 0.9).rem_euclid(palette.len() as f32)) as usize;
                        (palette[pi] << 8) | key_alpha
                    } else if is_rainbow {
                        // Seletor de cor "Arco-íris": colore as teclas acesas sem mudar a física do efeito
                        let pi = (ki + (t * 0.8) as usize) % palette.len();
                        (palette[pi] << 8) | key_alpha
                    } else {
                        (base_r << 24) | (base_g << 16) | (base_b << 8) | key_alpha
                    };

                    prev = prev.child(
                        div()
                            .absolute()
                            .left(px(OX + (x1 as f32) * SX))
                            .top(px(OY + (y1 as f32) * SY))
                            .w(px((((x2.saturating_sub(x1)) as f32) * SX).max(10.0)))
                            .h(px((((y2.saturating_sub(y1)) as f32) * SY).max(10.0)))
                            .rounded_sm()
                            .bg(rgba(color_hex)),
                    );
                }

                h_flex().w_full().justify_center().child(prev)
            })
            .child(
                // Prévia compacta e centralizada flutuando no fundo #f8f9fb
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .py(px(4.))
                    ,
            )
            .child(
                // Dois cards flutuantes lado a lado (estilo Ponteiro / SmartShift do MX Master 3S)
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Self::card("Modos de iluminação (15 efeitos)", IconName::Sun)
                                    .child(effects_wrap),
                            ),
                    )
                    .child(
                        div()
                            .w(px(290.))
                            .flex_shrink_0()
                            .child(
                                Self::card("Ajustes rápidos", IconName::Sun)
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .justify_between()
                                            .text_sm()
                                            .child(div().text_color(rgb(0x52525b)).child("Modo ativo"))
                                            .child(div().text_color(rgb(0x18181b)).child(active_label)),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(0x52525b))
                                                    .child(format!("Brilho: {bri}/5")),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap(px(6.))
                                                    .child(
                                                        Button::new("rgb-bri-minus")
                                                            .small()
                                                            .label("-")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.state.led.brightness =
                                                                    this.state.led.brightness.saturating_sub(1);
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        Button::new("rgb-bri-plus")
                                                            .small()
                                                            .label("+")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.state.led.brightness =
                                                                    (this.state.led.brightness + 1).min(5);
                                                                cx.notify();
                                                            })),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(0x52525b))
                                                    .child(format!("Velocidade: {spd}/4")),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap(px(6.))
                                                    .child(
                                                        Button::new("rgb-spd-minus")
                                                            .small()
                                                            .label("-")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.state.led.speed =
                                                                    this.state.led.speed.saturating_sub(1);
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        Button::new("rgb-spd-plus")
                                                            .small()
                                                            .label("+")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.state.led.speed =
                                                                    (this.state.led.speed + 1).min(4);
                                                                cx.notify();
                                                            })),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .gap(px(8.))
                                            .child(
                                                h_flex()
                                                    .w_full()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(rgb(0x52525b))
                                                            .child(if self.state.led.random_color {
                                                                "Cor: Arco-íris".to_string()
                                                            } else {
                                                                format!(
                                                                    "Cor: #{:02x}{:02x}{:02x}",
                                                                    self.state.led.color.r,
                                                                    self.state.led.color.g,
                                                                    self.state.led.color.b
                                                                )
                                                            }),
                                                    )
                                                    .child(
                                                        Button::new("rgb-random-toggle")
                                                            .small()
                                                            .with_variant(if self.state.led.random_color {
                                                                ButtonVariant::Primary
                                                            } else {
                                                                ButtonVariant::Ghost
                                                            })
                                                            .label("Arco-íris")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.state.led.random_color =
                                                                    !this.state.led.random_color;
                                                                cx.notify();
                                                            })),
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .w_full()
                                                    .gap(px(6.))
                                                    .flex_wrap()
                                                    .children(
                                                        [
                                                            (1u8, 0xff0000u32, 255u8, 0u8, 0u8),
                                                            (2u8, 0xff6600u32, 255u8, 102u8, 0u8),
                                                            (3u8, 0xffd400u32, 255u8, 212u8, 0u8),
                                                            (4u8, 0x00e05au32, 0u8, 224u8, 90u8),
                                                            (5u8, 0x00d4ffu32, 0u8, 212u8, 255u8),
                                                            (6u8, 0x0a93ffu32, 10u8, 147u8, 255u8),
                                                            (7u8, 0xa855f7u32, 168u8, 85u8, 247u8),
                                                            (8u8, 0xffffffu32, 255u8, 255u8, 255u8),
                                                        ]
                                                        .into_iter()
                                                        .map(|(idx, hex, r, g, b)| {
                                                            let selected = !self.state.led.random_color
                                                                && self.state.led.color.r == r
                                                                && self.state.led.color.g == g
                                                                && self.state.led.color.b == b;
                                                            div()
                                                                .id(("rgb-swatch", idx as usize))
                                                                .w(px(24.))
                                                                .h(px(24.))
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(rgb(hex))
                                                                .border_2()
                                                                .border_color(if selected {
                                                                    rgb(0x18181b)
                                                                } else {
                                                                    rgb(0xd4d4d8)
                                                                })
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.state.led.random_color = false;
                                                                    this.state.led.color_index = idx;
                                                                    this.state.led.color =
                                                                        logibasike_basike::Rgb::new(r, g, b);
                                                                    if this.state.connection
                                                                        == Some(logibasike_basike::KeyboardLink::Wired)
                                                                    {
                                                                        this.show_live_color(cx);
                                                                    }
                                                                    cx.notify();
                                                                }))
                                                        }),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        Button::new("rgb-apply-btn")
                                            .w_full()
                                            .with_variant(ButtonVariant::Primary)
                                            .label("Aplicar RGB")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let led = this.state.led;
                                                this.send(
                                                    "Gravando a iluminação…",
                                                    BasikeCommand::SetLighting(led),
                                                    move |_, _| format!("RGB atualizado: {}", led.effect.label()),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("rgb-live-btn")
                                            .w_full()
                                            .with_variant(ButtonVariant::Ghost)
                                            .label("Prévia cor ao vivo (USB)")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_live_color(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(rgb(0x64748b))
                                            .child(self.state.status_message.clone()),
                                    ),
                            ),
                    ),
            )
    }

    fn render_screen_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let usb_ready = self.state.can_upload_screen();
        let usb_msg = if usb_ready {
            "Cabo USB conectado — pronto para sincronizar relógio (0x0b) e enviar imagem 240×135 (0x0d + 0x0c)."
        } else {
            "Conecte o cabo USB (258a:019d) para enviar imagens ou GIFs. No dongle 2.4 GHz o upload fica bloqueado."
        };

        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(16.))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        div()
                            .w(px(300.))
                            .flex_shrink_0()
                            .child(
                                Self::card("Pré-visualização 240×135", IconName::LayoutDashboard).child(
                                    v_flex()
                                        .w(px(240.))
                                        .h(px(135.))
                                        .rounded_lg()
                                        .bg(rgb(0x0f172a))
                                        .items_center()
                                        .justify_center()
                                        .gap(px(4.))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(0xe2e8f0))
                                                .child("240 × 135 px"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x94a3b8))
                                                .child("RGB565 Big-Endian"),
                                        ),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Self::card("Controles & protocolo USB", IconName::Settings)
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(rgb(0x3f3f46))
                                            .child(usb_msg),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(rgb(0x64748b))
                                            .child("Protocolo real: relógio via cmd 0x0b e imagem 240×135 via 0x0d → 127× 0x0c → 0x0d. A troca entre relógio e imagem na telinha é feita no knob do teclado."),
                                    )
                                    .child(
                                        h_flex()
                                            .pt(px(8.))
                                            .flex_wrap()
                                            .gap(px(8.))
                                            .child(
                                                Button::new("basike-tft-clock-btn")
                                                    .small()
                                                    .label("Sincronizar relógio")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run(
                                                            "Sincronizando o relógio…",
                                                            io::clock_now,
                                                            |_, _, sent| format!("Relógio da telinha sincronizado: {sent}"),
                                                            cx,
                                                        );
                                                    })),
                                            )
                                            .child(
                                                Button::new("basike-tft-img-btn")
                                                    .small()
                                                    .label("Escolher imagem...")
                                                    .on_click(cx.listener(|_, _, _, cx| Self::pick_screen_image(cx))),
                                            )
                                            .child(
                                                Button::new("basike-tft-grad-btn")
                                                    .small()
                                                    .label("Enviar imagem teste (gradiente)")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run(
                                                            "Enviando a imagem de teste…",
                                                            || Ok((io::test_gradient()?, ())),
                                                            |_, _, ()| "Imagem de teste enviada para a telinha.".to_string(),
                                                            cx,
                                                        );
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .pt(px(6.))
                                            .text_xs()
                                            .text_color(rgb(0x52525b))
                                            .child(self.state.status_message.clone()),
                                    ),
                            ),
                    ),
            )
    }

    fn render_macros_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const DISP_W: f32 = 660.0;
        const DISP_H: f32 = 224.0;
        const OX: f32 = 0.0;
        const OY: f32 = 2.0;
        const SX: f32 = 0.936;
        const SY: f32 = 0.915;

        let active_idx = self
            .state
            .active_macro_idx
            .min(self.state.macros.len().saturating_sub(1));
        let active_name = self
            .state
            .macros
            .get(active_idx)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "Macro 1".to_string());
        let active_id = self.state.macros.get(active_idx).map(|m| m.id).unwrap_or(1);
        let active_events: Vec<MacroEvent> = self
            .state
            .macros
            .get(active_idx)
            .map(|m| m.events.clone())
            .unwrap_or_default();

        let used_usages: Vec<u8> = active_events.iter().map(|e| e.hid_usage).collect();

        let mut overlay = div()
            .relative()
            .w(px(DISP_W))
            .h(px(DISP_H))
            .flex_shrink_0()
            .child(
                img(basike_image())
                    .w(px(DISP_W))
                    .h(px(DISP_H))
                    .object_fit(ObjectFit::Fill),
            );

        for (idx, k) in KEYS.iter().enumerate() {
            let (x1, y1, x2, y2) = k.rect;
            let is_knob = k.label.eq_ignore_ascii_case("wheel") || k.led_index == 90;
            if is_knob || (x2 == 0 && y2 == 0) {
                continue;
            }
            let off = (k.led_index as usize) * 4;
            let hid_usage = if off + 4 <= 510 {
                let e = &self.state.keymap[off..off + 4];
                if e[0] == 0 && e[1] == 0 && e[2] == 0 {
                    e[3]
                } else {
                    0
                }
            } else {
                0
            };
            if hid_usage == 0 {
                continue;
            }
            let in_macro = used_usages.contains(&hid_usage);
            overlay = overlay.child(
                div()
                    .id(("basike-macro-key", idx))
                    .absolute()
                    .left(px(OX + (x1 as f32) * SX))
                    .top(px(OY + (y1 as f32) * SY))
                    .w(px((((x2.saturating_sub(x1)) as f32) * SX).max(10.0)))
                    .h(px((((y2.saturating_sub(y1)) as f32) * SY).max(10.0)))
                    .rounded_sm()
                    .border_1()
                    .border_color(if in_macro {
                        rgb(0x1d4ed8)
                    } else {
                        rgba(0x2563eb44)
                    })
                    .bg(if in_macro {
                        rgba(0x2563eb77)
                    } else {
                        rgba(0x2563eb14)
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(0x2563eb55)).border_color(rgb(0x2563eb)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let delay_ms = this.state.macro_delay_ms;
                        this.edit_active_macro(
                            |events| {
                                events.extend([false, true].map(|is_up| MacroEvent {
                                    delay_ms,
                                    is_up,
                                    hid_usage,
                                }));
                            },
                            cx,
                        );
                    })),
            );
        }

        // Seletor de macros salvas + "+ Nova" + "Renomear..."
        let mut mac_bar = h_flex().w_full().flex_wrap().items_center().gap(px(6.));
        for (mi, m) in self.state.macros.iter().enumerate() {
            let sel = mi == active_idx;
            mac_bar = mac_bar.child(
                div()
                    .id(("mac-slot-sel", mi))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .bg(if sel { rgb(0x2563eb) } else { rgb(0xf4f4f5) })
                    .border_1()
                    .border_color(if sel { rgb(0x2563eb) } else { rgb(0xe4e4e7) })
                    .text_xs()
                    .text_color(if sel { rgb(0xffffff) } else { rgb(0x27272a) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.active_macro_idx = mi;
                        cx.notify();
                    }))
                    .child(format!("#{} {}", m.id, m.name)),
            );
        }
        mac_bar = mac_bar
            .child(
                Button::new("basike-mac-add-btn")
                    .small()
                    .label("+ Nova")
                    .on_click(cx.listener(|this, _, _, cx| this.add_macro(cx))),
            )
            .child(
                Button::new("basike-mac-ren-btn")
                    .small()
                    .label("Renomear...")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_rename_dialog(window, cx)),
                    ),
            )
            .child(
                Button::new("basike-mac-del-btn")
                    .small()
                    .label("Apagar")
                    .on_click(cx.listener(|this, _, _, cx| this.delete_active_macro(cx))),
            );

        // Botões de delay (ms)
        let mut delay_row = h_flex()
            .gap(px(5.))
            .items_center()
            .child(div().text_xs().text_color(rgb(0x64748b)).child("Delay:"));
        for d in [20u16, 50, 100, 250] {
            let active = self.state.macro_delay_ms == d;
            delay_row = delay_row.child(
                div()
                    .id(("mac-delay", d as usize))
                    .px(px(8.))
                    .py(px(3.))
                    .rounded_sm()
                    .bg(if active { rgb(0x2563eb) } else { rgb(0xf4f4f5) })
                    .border_1()
                    .border_color(if active { rgb(0x2563eb) } else { rgb(0xe4e4e7) })
                    .text_xs()
                    .text_color(if active { rgb(0xffffff) } else { rgb(0x27272a) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.macro_delay_ms = d;
                        cx.notify();
                    }))
                    .child(format!("{d} ms")),
            );
        }

        // Timeline numerada de eventos
        let mut timeline = v_flex().w_full().gap(px(4.));
        if active_events.is_empty() {
            timeline = timeline.child(div().py(px(10.)).text_xs().text_color(rgb(0x64748b)).child(
                "Clique em qualquer tecla no teclado acima para montar a sequência desta macro.",
            ));
        } else {
            for (
                i,
                &MacroEvent {
                    delay_ms: delay,
                    is_up,
                    hid_usage: usage,
                },
            ) in active_events.iter().take(16).enumerate()
            {
                let row_bg = if i % 2 == 0 { 0xf8fafc } else { 0xffffff };
                let dir_badge = if is_up { "↑ Solta" } else { "↓ Aperta" };
                let dir_col = if is_up { 0x64748b } else { 0x1d4ed8 };
                timeline = timeline.child(
                    h_flex()
                        .w_full()
                        .px(px(10.))
                        .py(px(4.))
                        .rounded_sm()
                        .bg(rgb(row_bg))
                        .border_1()
                        .border_color(rgb(0xe4e4e7))
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .items_center()
                                .child(
                                    div()
                                        .w(px(22.))
                                        .text_color(rgb(0x94a3b8))
                                        .child(format!("{:02}", i + 1)),
                                )
                                .child(div().w(px(64.)).text_color(rgb(dir_col)).child(dir_badge))
                                .child(
                                    div()
                                        .text_color(rgb(0x18181b))
                                        .child(describe_keymap_entry([0, 0, 0, usage])),
                                ),
                        )
                        .child(div().text_color(rgb(0x64748b)).child(format!("{delay} ms"))),
                );
            }
            if active_events.len() > 16 {
                timeline = timeline.child(
                    div()
                        .pt(px(2.))
                        .text_xs()
                        .text_color(rgb(0x64748b))
                        .child(format!("... +{} eventos", active_events.len() - 16)),
                );
            }
        }

        v_flex()
            .w_full()
            .min_w_0()
            .flex_1()
            .items_center()
            .gap(px(14.))
            .child(overlay)
            .child(
                div().w_full().max_w(px(720.)).child(
                    Self::card("Editor de Macros (cmd 0x05)", IconName::LayoutDashboard)
                        .child(mac_bar)
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .pt(px(4.))
                                .child(delay_row)
                                .child(
                                    h_flex()
                                        .gap(px(6.))
                                        .child(
                                            Button::new("basike-macro-pop-btn")
                                                .small()
                                                .label("Apagar última")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.edit_active_macro(
                                                        |events| {
                                                            events.truncate(
                                                                events.len().saturating_sub(2),
                                                            )
                                                        },
                                                        cx,
                                                    )
                                                })),
                                        )
                                        .child(
                                            Button::new("basike-macro-clear-btn")
                                                .small()
                                                .label("Limpar")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.edit_active_macro(Vec::clear, cx)
                                                })),
                                        )
                                        .child(
                                            Button::new("basike-macro-save-btn")
                                                .small()
                                                .label("Gravar macro no teclado")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.write_active_macro(cx)
                                                })),
                                        ),
                                ),
                        )
                        .child(timeline)
                        .child(div().pt(px(4.)).text_xs().text_color(rgb(0x52525b)).child(
                            format!(
                                "Editando #{active_id} \"{active_name}\"  ·  {}",
                                self.state.status_message
                            ),
                        )),
                ),
            )
    }

    fn kv_row(k: &'static str, v: String) -> impl IntoElement {
        h_flex()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .items_center()
            .justify_between()
            .child(div().text_sm().text_color(rgb(0x64748b)).child(k))
            .child(div().text_sm().text_color(rgb(0x18181b)).child(v))
    }

    fn render_device_tab(&self) -> impl IntoElement {
        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(16.))
            .child(
                Self::card("Detalhes do dispositivo", IconName::Settings)
                    .child(Self::kv_row("Modelo", "Basike BA-KEY391 (Ba-YEK391)".to_string()))
                    .child(Self::kv_row("Conexão", self.connection_detail_text().to_string()))
                    .child(Self::kv_row("Telinha integrada", "240×135 px · RGB565 Big-Endian".to_string()))
                    .child(Self::kv_row("Teclas mapeadas", format!("{} teclas · {} atalhos FN1", KEYS.len(), FN1_DEFAULTS.len())))
                    .child(Self::kv_row("Hibernação padrão", "180 s".to_string())),
            )
            .child(
                Self::card("Memória interna & Protocolo", IconName::SquareTerminal).child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_sm()
                        .text_color(rgb(0x52525b))
                        .child("Driver isolado em crates/logibasike-basike (HID Feature Report 0x09 · 520 bytes). Não interfere no HID++ do MX Master 3S. As gravações vão direto para a memória onboard do teclado para manter as configs no dual boot."),
                ),
            )
    }

    fn render_key_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.selected_key.and_then(|i| KEYS.get(i)) {
            Some(k) => {
                let fn_text = FN1_DEFAULTS
                    .iter()
                    .find(|f| f.key_id == k.id)
                    .map(|f| format!("tipo=0x{:02x} · código=0x{:02x}", f.action_type, f.code))
                    .unwrap_or_else(|| "Nenhum".to_string());
                let is_knob = k.label.eq_ignore_ascii_case("wheel") || k.led_index == 90;
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_base()
                            .text_color(rgb(0x18181b))
                            .child(if is_knob {
                                "Knob (clique)"
                            } else {
                                match k.led_index {
                                    63 => "Ç",
                                    68 => "´ / `",
                                    69 => "~ / ^",
                                    70 => "; / :",
                                    74 => "[ / {",
                                    75 => "] / }",
                                    10 => "\\ / |",
                                    _ => k.label,
                                }
                            }),
                    )
                    .child(Self::kv_row(
                        "Tecla original",
                        match k.led_index {
                            63 => "Ç",
                            68 => "´ / `",
                            69 => "~ / ^",
                            70 => "; / :",
                            74 => "[ / {",
                            75 => "] / }",
                            10 => r"\ / |",
                            90 => "Knob (clique)",
                            _ => k.label,
                        }
                        .to_string(),
                    ))
                    .child(Self::kv_row(
                        "Função atual",
                        {
                            let off = (k.led_index as usize) * 4;
                            if off + 4 <= 510 {
                                let e = [
                                    self.state.keymap[off],
                                    self.state.keymap[off + 1],
                                    self.state.keymap[off + 2],
                                    self.state.keymap[off + 3],
                                ];
                                describe_keymap_entry(e)
                            } else {
                                "—".to_string()
                            }
                        },
                    ))
                    .child(Self::kv_row("Slot no mapa", format!("{}", k.led_index)))
                    .child(Self::kv_row("Índice LED", format!("{}", k.led_index)))
                    .child(Self::kv_row("Posição", format!("({}, {})", k.rect.0, k.rect.1)))
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .pt(px(4.))
                            .gap(px(2.))
                            .child(div().text_xs().text_color(rgb(0x64748b)).child("FN1 padrão"))
                            .child(div().text_xs().text_color(rgb(0x18181b)).child(fn_text)),
                    )
                    .when(is_knob, |el| {
                        el.child(
                            div()
                                .pt(px(4.))
                                .text_xs()
                                .text_color(rgb(0x64748b))
                                .child("Giro horário/anti-horário exibe [ses+]/[ses-] direto na telinha do teclado."),
                        )
                    })
            }
            None => v_flex().w_full().min_w_0().child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(rgb(0x64748b))
                    .child("Selecione uma tecla na foto para ver os detalhes aqui e abrir o menu ABNT2 abaixo."),
            ),
        };

        v_flex()
            .w(px(260.))
            .flex_shrink_0()
            .h_full()
            .p(px(18.))
            .gap(px(12.))
            .bg(rgb(0xffffff))
            .border_l_1()
            .border_color(rgb(0xe4e4e7))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x18181b))
                    .child("Informações da tecla"),
            )
            .child(content)
            .child(
                v_flex()
                    .w_full()
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(rgb(0xf4f4f5))
                    .gap(px(4.))
                    .child(div().text_xs().text_color(rgb(0x64748b)).child("Conexão"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x18181b))
                            .child(self.connection_detail_text().to_string()),
                    ),
            )
            .when_some(self.selected_key.and_then(|i| KEYS.get(i)), |el, k| {
                let slot = k.led_index as usize;
                let lbl = k.label;
                el.child(
                    Button::new("basike-keymap-reset-one-btn")
                        .small()
                        .label("Restaurar esta tecla")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let offset = slot * 4;
                            let entry = [0, 1, 2, 3].map(|i| DEFAULT_KEYMAP_512[offset + i]);
                            this.remap_slot(slot, entry, lbl, cx);
                        })),
                )
            })
            .child(
                Button::new("basike-keymap-reset-btn")
                    .small()
                    .label("Restaurar padrão ABNT2")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.write_keymap(
                            &DEFAULT_KEYMAP_512,
                            "Mapa de teclas padrão ABNT2 restaurado!".to_string(),
                            cx,
                        );
                    })),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(rgb(0xf4f4f5))
                    .text_xs()
                    .text_color(rgb(0x64748b))
                    .child(self.state.status_message.clone()),
            )
    }
}

impl Render for BasikeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.tab == BasikeTab::Rgb
            && !matches!(
                self.state.led.effect,
                logibasike_basike::LedEffect::Off | logibasike_basike::LedEffect::FixedOn
            )
        {
            window.request_animation_frame();
        }
        let app_view = self.app_view.clone();
        let show_inspector = self.tab == BasikeTab::Keys;

        v_flex()
            .w_full()
            .h_full()
            .bg(rgb(0xf8f9fb))
            // Barra superior (igual ao OpenLogi MX Master 3S)
            .child(
                h_flex()
                    .w_full()
                    .h(px(56.))
                    .px(px(20.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .bg(rgb(0xffffff))
                    .border_b_1()
                    .border_color(rgb(0xe4e4e7))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(14.))
                            .child(
                                div()
                                    .id("basike-back-btn")
                                    .px(px(8.))
                                    .py(px(4.))
                                    .rounded_md()
                                    .text_sm()
                                    .text_color(rgb(0x3f3f46))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0xf4f4f5)))
                                    .on_click(move |_, _, cx| {
                                        app_view.update(cx, |this, cx| this.close_basike(cx));
                                    })
                                    .child("< Dispositivos"),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(rgb(0x18181b))
                                    .child("Basike BA-KEY391"),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded_md()
                                    .bg(rgb(0xf4f4f5))
                                    .text_xs()
                                    .text_color(rgb(0x52525b))
                                    .child(self.connection_badge_text()),
                            )
                            .child(
                                Button::new("basike-detect-btn")
                                    .small()
                                    .label("Detectar teclado")
                                    .on_click(cx.listener(|this, _, _, cx| this.detect(cx))),
                            ),
                    ),
            )
            // Corpo principal: sidebar + canvas central (+ inspetor apenas em Teclas/FN1)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    // Sidebar esquerda
                    .child(
                        v_flex()
                            .w(px(210.))
                            .flex_shrink_0()
                            .h_full()
                            .p(px(12.))
                            .gap(px(4.))
                            .bg(rgb(0xffffff))
                            .border_r_1()
                            .border_color(rgb(0xe4e4e7))
                            .child(self.sidebar_item("tab-keys", "Mapeamento", IconName::SquareTerminal, BasikeTab::Keys, cx))
                            .child(self.sidebar_item("tab-rgb", "Iluminação", IconName::Sun, BasikeTab::Rgb, cx))
                            .child(self.sidebar_item("tab-screen", "Tela", IconName::Eye, BasikeTab::Screen, cx))
                            .child(self.sidebar_item("tab-macros", "Macros", IconName::LayoutDashboard, BasikeTab::Macros, cx))
                            .child(self.sidebar_item("tab-device", "Dispositivo", IconName::Settings, BasikeTab::Device, cx)),
                    )
                    // Canvas central leve
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(28.))
                            .bg(rgb(0xf8f9fb))
                            .child(match self.tab {
                                BasikeTab::Keys => self.render_keys_tab(cx).into_any_element(),
                                BasikeTab::Rgb => self.render_rgb_tab(cx).into_any_element(),
                                BasikeTab::Screen => self.render_screen_tab(cx).into_any_element(),
                                BasikeTab::Macros => self.render_macros_tab(cx).into_any_element(),
                                BasikeTab::Device => self.render_device_tab().into_any_element(),
                            }),
                    )
                    // Inspetor direito apenas na aba de teclas
                    .when(show_inspector, |el| el.child(self.render_key_inspector(cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::Root;
    use logibasike_basike::Rgb;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::services::assets::AssetResolver;
    use crate::services::ipc::Command;
    use crate::state::Sources;

    /// A tela do Basike numa janela, sem tocar no arquivo salvo do usuário, e
    /// os pedidos que o agent receberia.
    fn open_view(
        cx: &mut gpui::TestAppContext,
    ) -> (
        Entity<BasikeView>,
        UnboundedReceiver<Command>,
        &mut gpui::VisualTestContext,
    ) {
        let (commands, requests) = unbounded_channel();
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::ui::theme::register_builtin_themes(cx);
            let state = cx.new(|_| {
                AppState::new(Sources::in_memory(
                    openlogi_core::config::Config::ephemeral(),
                    &AssetResolver::new(),
                    commands,
                ))
            });
            AppState::set_global(state, cx);
        });
        let mut basike = None;
        let (_, visual) = cx.add_window_view(|window, cx| {
            let app = cx.new(|cx| AppView::new(window, cx));
            let view = cx.new(|_| {
                let mut view = BasikeView::new(app);
                view.state = BasikePanelState::default();
                view.store_path = None;
                view
            });
            basike = Some(view.clone());
            Root::new(view, window, cx)
        });
        (basike.expect("view"), requests, visual)
    }

    fn next_basike(requests: &mut UnboundedReceiver<Command>) -> Option<RunBasike> {
        std::iter::from_fn(|| requests.try_recv().ok()).find_map(|command| match command {
            Command::RunBasike(request) => Some(request),
            _ => None,
        })
    }

    #[gpui::test]
    fn only_one_keyboard_operation_runs_at_a_time(cx: &mut gpui::TestAppContext) {
        let (view, mut requests, cx) = open_view(cx);
        view.update(cx, |view, cx| {
            for (name, color) in [("primeira", 1), ("segunda", 2)] {
                view.send(
                    "…",
                    BasikeCommand::ShowColor(Rgb {
                        r: color,
                        g: 0,
                        b: 0,
                    }),
                    move |_, _| format!("{name} ok"),
                    cx,
                );
            }
        });
        cx.run_until_parked();
        let request = next_basike(&mut requests).expect("one request");
        assert_eq!(
            request.command,
            BasikeCommand::ShowColor(Rgb { r: 1, g: 0, b: 0 })
        );
        assert!(next_basike(&mut requests).is_none());
        view.read_with(cx, |view, _| assert!(view.busy));
        request
            .reply
            .send(Ok(KeyboardLink::Wired))
            .expect("waiting");
        cx.run_until_parked();
        view.read_with(cx, |view, _| {
            assert!(!view.busy);
            assert_eq!(view.state.status_message, "primeira ok");
        });
    }

    #[gpui::test]
    fn a_failed_operation_reports_and_changes_nothing(cx: &mut gpui::TestAppContext) {
        let (view, mut requests, cx) = open_view(cx);
        // `None` is an agent that went away without answering.
        for answer in [Some(BasikeError::WiredRequired), None] {
            view.update(cx, |view, cx| {
                view.write_keymap(&[0; 512], String::new(), cx);
            });
            cx.run_until_parked();
            let request = next_basike(&mut requests).expect("a request");
            if let Some(error) = answer {
                request.reply.send(Err(error)).expect("waiting");
            } else {
                drop(request);
            }
            cx.run_until_parked();
            view.read_with(cx, |view, _| {
                assert!(!view.busy);
                assert!(view.state.status_message.starts_with("Erro: "));
                assert_eq!(view.state.keymap, DEFAULT_KEYMAP_512);
            });
        }
    }

    #[gpui::test]
    fn a_key_map_the_keyboard_accepted_becomes_the_current_one(cx: &mut gpui::TestAppContext) {
        let (view, mut requests, cx) = open_view(cx);
        view.update(cx, |view, cx| view.remap_slot(9, [0, 0, 0, 5], "B", cx));
        cx.run_until_parked();
        let request = next_basike(&mut requests).expect("a request");
        let BasikeCommand::SetKeymap(sent) = &request.command else {
            panic!("not a key map: {:?}", request.command);
        };
        assert_eq!(sent.len(), 512);
        let sent = sent.clone();
        request
            .reply
            .send(Ok(KeyboardLink::Wired))
            .expect("waiting");
        cx.run_until_parked();
        view.read_with(cx, |view, _| assert_eq!(view.state.keymap[..], sent[..]));
    }

    #[gpui::test]
    fn the_rename_dialog_renames_the_active_macro(cx: &mut gpui::TestAppContext) {
        let (view, _requests, cx) = open_view(cx);
        cx.update(|window, cx| {
            window.activate_window();
            view.update(cx, |view, cx| view.open_rename_dialog(window, cx));
            window.draw(cx).clear(cx);
        });
        cx.simulate_input(" nova");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        view.read_with(cx, |view, _| {
            assert_eq!(view.state.macros[0].name, "Macro 1 nova");
            assert_eq!(view.state.macros[1].name, "Macro 2");
        });
    }

    #[gpui::test]
    fn a_macro_still_bound_to_a_key_is_not_deleted(cx: &mut gpui::TestAppContext) {
        let (view, _requests, cx) = open_view(cx);
        view.update(cx, |view, cx| {
            view.state.keymap = view.state.keymap_with(9, macro_entry(1)).expect("slot 9");
            view.delete_active_macro(cx);
            assert_eq!(view.state.macros.len(), 2);
            view.state.keymap = DEFAULT_KEYMAP_512;
            view.delete_active_macro(cx);
            assert_eq!(view.state.macros.len(), 1);
            assert_eq!(view.state.macros[0].id, 2);
        });
    }
}
