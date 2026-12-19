//! Tela visual isolada do teclado Basike BA-KEY391 em GPUI.

use std::path::PathBuf;

use gpui::{
    AnyElement, AppContext as _, Bounds, Context, StyledImage as _, InteractiveElement as _, IntoElement, ParentElement, Render,
    StatefulInteractiveElement as _, Styled, Window, WindowBounds, WindowOptions, div, img, px,
    rgb, size,
};
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex, v_flex,
};
use logibasike_basike::keymap::KEYS;
use logibasike_basike::ConnectionKind;

use super::{BasikePanelState, BasikeSection};

fn basike_image_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/features/basike/keyimg.png")
}

/// Cartão do Basike BA-KEY391 exibido lado a lado com o MX Master 3S na galeria.
pub fn basike_gallery_card() -> AnyElement {
    div()
        .id("basike-home-card")
        .w(px(280.))
        .h(px(240.))
        .p(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(0xd4d4d8))
        .bg(rgb(0xf4f4f5))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(0x2563eb)).bg(rgb(0xeff6ff)))
        .on_click(|_, _, cx| {
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(860.), px(620.)),
                    cx,
                ))),
                ..Default::default()
            };
            let _ = cx.open_window(opts, |_, cx| cx.new(|_| BasikeView::new()));
        })
        .child(
            v_flex()
                .size_full()
                .justify_between()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(div().text_xs().text_color(rgb(0x52525b)).child("USB / 2.4 GHz"))
                        .child(div().text_xs().text_color(rgb(0x2563eb)).child("Basike")),
                )
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .items_center()
                        .py(px(8.))
                        .child(
                            img(basike_image_path())
                                .w(px(240.))
                                .h(px(110.))
                                .object_fit(gpui::ObjectFit::Contain),
                        ),
                )
                .child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(div().text_sm().text_color(rgb(0x18181b)).child("Basike BA-KEY391"))
                        .child(
                            div()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(rgb(0xe4e4e7))
                                .text_xs()
                                .text_color(rgb(0x3f3f46))
                                .child("Teclado"),
                        ),
                ),
        )
        .into_any_element()
}

pub struct BasikeView {
    pub state: BasikePanelState,
    pub selected_key_id: Option<u8>,
}

impl Default for BasikeView {
    fn default() -> Self {
        Self {
            state: BasikePanelState::default(),
            selected_key_id: None,
        }
    }
}

impl BasikeView {
    pub fn new() -> Self {
        Self::default()
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.state.active_section;
        let tabs = [
            ("basike-tab-rgb", "RGB", BasikeSection::Rgb),
            ("basike-tab-screen", "Telinha TFT", BasikeSection::Screen),
            ("basike-tab-keys", "Teclas / FN1", BasikeSection::Keys),
            ("basike-tab-macros", "Macros", BasikeSection::Macros),
        ];

        h_flex().gap(px(8.)).children(tabs.into_iter().map(|(id, label, sec)| {
            let variant = if active == sec {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            Button::new(id)
                .label(label)
                .small()
                .with_variant(variant)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.active_section = sec;
                    cx.notify();
                }))
        }))
    }

    fn render_rgb(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.state.led.effect;
        let effects = BasikePanelState::available_effects();

        v_flex()
            .gap(px(12.))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(effects.iter().enumerate().map(|(i, &eff)| {
                        let variant = if eff == current {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        };
                        Button::new(("basike-eff", i))
                            .label(eff.label())
                            .small()
                            .with_variant(variant)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.led.effect = eff;
                                cx.notify();
                            }))
                    })),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(format!("Brilho: {}/5", self.state.led.brightness))
                    .child(
                        Button::new("basike-bri-dn")
                            .label("-")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.led.brightness =
                                    this.state.led.brightness.saturating_sub(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("basike-bri-up")
                            .label("+")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.led.brightness = (this.state.led.brightness + 1).min(5);
                                cx.notify();
                            })),
                    )
                    .child(format!("Velocidade: {}/4", self.state.led.speed))
                    .child(
                        Button::new("basike-spd-dn")
                            .label("-")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.led.speed = this.state.led.speed.saturating_sub(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("basike-spd-up")
                            .label("+")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.led.speed = (this.state.led.speed + 1).min(4);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Button::new("basike-apply-led")
                    .label("Aplicar RGB no teclado")
                    .with_variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Err(e) = this.state.apply_led() {
                            this.state.status_message = format!("Erro ao aplicar RGB: {e}");
                        }
                        cx.notify();
                    })),
            )
    }

    fn render_screen(&self) -> impl IntoElement {
        let mode_text = match self.state.connection {
            Some(ConnectionKind::Wired) => {
                "Cabo USB detectado: envio de imagens/GIFs (240x135 RGB565) liberado."
            }
            Some(ConnectionKind::Wireless24G) => {
                "Conectado via 2.4 GHz: plugue o cabo USB para enviar imagens/GIFs."
            }
            None => "Clique em Detectar para verificar se o teclado está no cabo USB.",
        };
        v_flex()
            .gap(px(8.))
            .child("Telinha TFT 240x135 (formato RGB565 Big-Endian, cmd 0x0f / 0x0b)")
            .child(mode_text)
    }

    fn render_keys(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_info = self
            .selected_key_id
            .and_then(|id| KEYS.iter().find(|k| k.id == id))
            .map(|k| {
                format!(
                    "Selecionada: K{} ({}) | code=0x{:02x} | LED idx={} | rect={:?}",
                    k.id, k.label, k.code, k.led_index, k.rect
                )
            })
            .unwrap_or_else(|| "Clique em uma tecla para ver o código e o índice do LED.".to_string());

        v_flex()
            .gap(px(8.))
            .child(format!(
                "{} teclas mapeadas | {} atalhos padrão FN1",
                self.state.key_count, self.state.fn1_count
            ))
            .child(selected_info)
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(KEYS.iter().take(48).map(|k| {
                        let id = k.id;
                        let variant = if self.selected_key_id == Some(id) {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        };
                        Button::new(("basike-key", id as usize))
                            .label(k.label)
                            .small()
                            .with_variant(variant)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_key_id = Some(id);
                                cx.notify();
                            }))
                    })),
            )
    }

    fn render_macros(&self) -> impl IntoElement {
        v_flex()
            .gap(px(8.))
            .child("Editor de Macros (cmd_id = 0x03)")
            .child("Pronto para receber gravação de sequências e atrasos no próximo passo.")
    }
}

impl Render for BasikeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.state.active_section {
            BasikeSection::Rgb => self.render_rgb(cx).into_any_element(),
            BasikeSection::Screen => self.render_screen().into_any_element(),
            BasikeSection::Keys => self.render_keys(cx).into_any_element(),
            BasikeSection::Macros => self.render_macros().into_any_element(),
        };

        v_flex()
            .size_full()
            .p(px(20.))
            .gap(px(14.))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x18181b))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_lg().child("Basike BA-KEY391"))
                    .child(
                        Button::new("basike-detect")
                            .label("Detectar teclado")
                            .small()
                            .with_variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(e) = this.state.refresh_device() {
                                    this.state.status_message = format!("Erro: {e}");
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .p(px(8.))
                    .rounded(px(10.))
                    .bg(rgb(0xf4f4f5))
                    .child(
                        img(basike_image_path())
                            .w(px(620.))
                            .h(px(210.))
                            .object_fit(gpui::ObjectFit::Contain),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(div().text_sm().text_color(rgb(0x3f3f46)).child(self.state.status_message.clone()))
            .child(body)
    }
}
