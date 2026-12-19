//! Tela interna do Basike BA-KEY391 seguindo o visual nativo do OpenLogi.

use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render,
    StatefulInteractiveElement as _, Styled, StyledImage as _, Window, div, img, px, rgb,
};
use gpui_kit::component::{
    Icon, IconName, Sizable as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex, v_flex,
};
use logibasike_basike::keymap::{FN1_DEFAULTS, KEYS};
use logibasike_basike::{ConnectionKind, DEFAULT_SLEEP_SECS, PID_WIRED, PID_WIRELESS, VID};

use crate::app::AppView;
use super::{BasikePanelState, BasikeSection};

fn basike_image_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/features/basike/keyimg.png")
}

fn card(title: &'static str, icon: IconName) -> gpui::Div {
    v_flex()
        .w_full()
        .p(px(18.))
        .gap(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(0xe4e4e7))
        .bg(rgb(0xffffff))
        .child(
            h_flex()
                .gap(px(8.))
                .items_center()
                .child(Icon::new(icon).small().text_color(rgb(0x52525b)))
                .child(div().text_sm().text_color(rgb(0x18181b)).child(title)),
        )
}

/// Cartão do Basike BA-KEY391 exibido lado a lado com o MX Master 3S na galeria.
pub fn basike_gallery_card(app_view: Entity<AppView>) -> AnyElement {
    div()
        .id("basike-home-card")
        .w(px(380.))
        .h(px(292.))
        .p(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(0xd4d4d8))
        .bg(rgb(0xf4f4f5))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(0x2563eb)).bg(rgb(0xeff6ff)))
        .on_click(move |_, _, cx| {
            app_view.update(cx, |this, cx| {
                this.open_basike(cx);
            });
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
                                .w(px(330.))
                                .h(px(175.))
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
    pub show_device_tab: bool,
    parent: Option<Entity<AppView>>,
}

impl Default for BasikeView {
    fn default() -> Self {
        Self {
            state: BasikePanelState {
                active_section: BasikeSection::Keys,
                ..BasikePanelState::default()
            },
            selected_key_id: None,
            show_device_tab: false,
            parent: None,
        }
    }
}

impl BasikeView {
    pub fn new(parent: Entity<AppView>) -> Self {
        Self {
            parent: Some(parent),
            ..Self::default()
        }
    }

    fn sidebar_item(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        is_active: bool,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .cursor_pointer()
            .bg(if is_active { rgb(0xf4f4f5) } else { rgb(0xffffff) })
            .text_color(if is_active { rgb(0x18181b) } else { rgb(0x52525b) })
            .hover(|s| s.bg(rgb(0xf4f4f5)))
            .on_click(cx.listener(move |this, _, _, cx| {
                on_click(this, cx);
            }))
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(Icon::new(icon).small().text_color(if is_active {
                        rgb(0x18181b)
                    } else {
                        rgb(0x71717a)
                    }))
                    .child(div().text_sm().child(label)),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.state.active_section;
        let is_dev = self.show_device_tab;

        v_flex()
            .w(px(200.))
            .h_full()
            .p(px(12.))
            .gap(px(4.))
            .border_r_1()
            .border_color(rgb(0xe4e4e7))
            .bg(rgb(0xffffff))
            .child(self.sidebar_item(
                "basike-nav-keys",
                "Teclas / FN1",
                IconName::SquareTerminal,
                !is_dev && active == BasikeSection::Keys,
                |this, cx| {
                    this.show_device_tab = false;
                    this.state.active_section = BasikeSection::Keys;
                    cx.notify();
                },
                cx,
            ))
            .child(self.sidebar_item(
                "basike-nav-rgb",
                "Iluminação RGB",
                IconName::Sun,
                !is_dev && active == BasikeSection::Rgb,
                |this, cx| {
                    this.show_device_tab = false;
                    this.state.active_section = BasikeSection::Rgb;
                    cx.notify();
                },
                cx,
            ))
            .child(self.sidebar_item(
                "basike-nav-screen",
                "Telinha TFT",
                IconName::Settings,
                !is_dev && active == BasikeSection::Screen,
                |this, cx| {
                    this.show_device_tab = false;
                    this.state.active_section = BasikeSection::Screen;
                    cx.notify();
                },
                cx,
            ))
            .child(self.sidebar_item(
                "basike-nav-macros",
                "Macros",
                IconName::LayoutDashboard,
                !is_dev && active == BasikeSection::Macros,
                |this, cx| {
                    this.show_device_tab = false;
                    this.state.active_section = BasikeSection::Macros;
                    cx.notify();
                },
                cx,
            ))
            .child(self.sidebar_item(
                "basike-nav-device",
                "Dispositivo",
                IconName::Settings,
                is_dev,
                |this, cx| {
                    this.show_device_tab = true;
                    cx.notify();
                },
                cx,
            ))
    }

    fn render_center(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let hero_card = v_flex()
            .w_full()
            .p(px(16.))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(0xe4e4e7))
            .bg(rgb(0xffffff))
            .items_center()
            .child(
                img(basike_image_path())
                    .w(px(620.))
                    .h(px(210.))
                    .object_fit(gpui::ObjectFit::Contain),
            );

        let body: AnyElement = if self.show_device_tab {
            let conn = match self.state.connection {
                Some(ConnectionKind::Wired) => format!("Cabo USB ({VID:04x}:{PID_WIRED:04x})"),
                Some(ConnectionKind::Wireless24G) => {
                    format!("Receptor 2.4 GHz ({VID:04x}:{PID_WIRELESS:04x})")
                }
                None => "Não detectado ainda — clique em Detectar teclado".to_string(),
            };
            v_flex()
                .w_full()
                .gap(px(14.))
                .child(
                    card("Detalhes do dispositivo", IconName::Info)
                        .child(
                            h_flex()
                                .justify_between()
                                .child(div().text_sm().text_color(rgb(0x71717a)).child("Modelo"))
                                .child(div().text_sm().text_color(rgb(0x18181b)).child("Basike BA-KEY391 (Ba-YEK391)")),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .child(div().text_sm().text_color(rgb(0x71717a)).child("Conexão"))
                                .child(div().text_sm().text_color(rgb(0x18181b)).child(conn)),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .child(div().text_sm().text_color(rgb(0x71717a)).child("Telinha integrada"))
                                .child(div().text_sm().text_color(rgb(0x18181b)).child("240×135 px · RGB565 Big-Endian")),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .child(div().text_sm().text_color(rgb(0x71717a)).child("Hibernação padrão"))
                                .child(div().text_sm().text_color(rgb(0x18181b)).child(format!("{DEFAULT_SLEEP_SECS} s"))),
                        ),
                )
                .child(
                    card("Configuração & Protocolo", IconName::Folder)
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x71717a))
                                .child("Driver isolado em crates/logibasike-basike (HID Feature Report 0x09 · 520 bytes). Não interfere no HID++ do MX Master 3S."),
                        ),
                )
                .into_any_element()
        } else {
            match self.state.active_section {
                BasikeSection::Rgb => {
                    let current = self.state.led.effect;
                    let effects = BasikePanelState::available_effects();
                    v_flex()
                        .w_full()
                        .gap(px(14.))
                        .child(hero_card)
                        .child(
                            card("Modos de iluminação (20 efeitos)", IconName::Sun).child(
                                h_flex().flex_wrap().gap(px(6.)).children(
                                    effects.iter().enumerate().map(|(i, &eff)| {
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
                                    }),
                                ),
                            ),
                        )
                        .into_any_element()
                }
                BasikeSection::Keys => v_flex()
                    .w_full()
                    .gap(px(14.))
                    .child(hero_card)
                    .child(
                        card("Teclas mapeadas (100 teclas · 39 atalhos FN1)", IconName::SquareTerminal)
                            .child(h_flex().flex_wrap().gap(px(4.)).children(KEYS.iter().map(|k| {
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
                            }))),
                    )
                    .into_any_element(),
                BasikeSection::Screen => v_flex()
                    .w_full()
                    .gap(px(14.))
                    .child(hero_card)
                    .child(
                        card("Telinha TFT 240×135", IconName::LayoutDashboard)
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x52525b))
                                    .child(div().w_full().min_w_0().child("O firmware aceita frames RGB565 Big-Endian (64.800 bytes por frame) via cmd_id = 0x0f. O envio de imagem/GIF requer o cabo USB conectado.")),
                            ),
                    )
                    .into_any_element(),
                BasikeSection::Macros => v_flex()
                    .w_full()
                    .gap(px(14.))
                    .child(hero_card)
                    .child(
                        card("Editor de Macros", IconName::LayoutDashboard)
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x52525b))
                                    .child("As macros são enviadas para a memória do teclado via cmd_id = 0x03 (delay de 20 ms por pacote)."),
                            ),
                    )
                    .into_any_element(),
            }
        };

        v_flex()
            .flex_1().min_w_0()
            .h_full()
            .p(px(22.))
            .gap(px(14.))
            .bg(rgb(0xf8f9fb))
            .child(body)
    }

    fn render_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.show_device_tab {
            v_flex()
                .gap(px(10.))
                .child(div().text_base().text_color(rgb(0x18181b)).child("Status"))
                .child(div().text_sm().text_color(rgb(0x52525b)).child(self.state.status_message.clone()))
                .into_any_element()
        } else {
            match self.state.active_section {
                BasikeSection::Keys => {
                    let detail = self
                        .selected_key_id
                        .and_then(|id| KEYS.iter().find(|k| k.id == id))
                        .map(|k| {
                            let fn1_note = if FN1_DEFAULTS.iter().any(|f| f.key_id == k.id) {
                                "Sim (possui ação padrão FN1)"
                            } else {
                                "Não"
                            };
                            format!(
                                "Tecla K{} ({})\nCódigo HID/VK: 0x{:02x}\nÍndice LED: {}\nCamada FN1: {}\nÁrea: {:?}",
                                k.id, k.label, k.code, k.led_index, fn1_note, k.rect
                            )
                        })
                        .unwrap_or_else(|| {
                            "Selecione uma tecla no painel central para ver o código, índice do LED e ação FN1."
                                .to_string()
                        });
                    v_flex()
                        .gap(px(10.))
                        .child(div().text_base().text_color(rgb(0x18181b)).child("Inspetor de teclas"))
                        .child(div().text_sm().text_color(rgb(0x52525b)).child(detail))
                        .into_any_element()
                }
                BasikeSection::Rgb => v_flex()
                    .gap(px(12.))
                    .child(div().text_base().text_color(rgb(0x18181b)).child("Ajustes RGB"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x3f3f46))
                            .child(format!("Modo: {}", self.state.led.effect.label())),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .items_center()
                            .child(format!("Brilho: {}/5", self.state.led.brightness))
                            .child(
                                Button::new("basike-bri-dn").label("-").small().on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.state.led.brightness =
                                            this.state.led.brightness.saturating_sub(1);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                Button::new("basike-bri-up").label("+").small().on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.state.led.brightness =
                                            (this.state.led.brightness + 1).min(5);
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .items_center()
                            .child(format!("Velocidade: {}/4", self.state.led.speed))
                            .child(
                                Button::new("basike-spd-dn").label("-").small().on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.state.led.speed =
                                            this.state.led.speed.saturating_sub(1);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                Button::new("basike-spd-up").label("+").small().on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.state.led.speed = (this.state.led.speed + 1).min(4);
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        Button::new("basike-apply-led")
                            .label("Aplicar RGB")
                            .with_variant(ButtonVariant::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(e) = this.state.apply_led() {
                                    this.state.status_message =
                                        format!("Erro ao aplicar RGB: {e}");
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
                BasikeSection::Screen => {
                    let conn_txt = match self.state.connection {
                        Some(ConnectionKind::Wired) => {
                            "Cabo USB conectado: pronto para enviar PNG/GIF."
                        }
                        Some(ConnectionKind::Wireless24G) => {
                            "Modo 2.4 GHz: conecte o cabo USB para enviar imagens."
                        }
                        None => "Clique em Detectar teclado para checar o cabo USB.",
                    };
                    v_flex()
                        .gap(px(10.))
                        .child(div().text_base().text_color(rgb(0x18181b)).child("Telinha TFT"))
                        .child(div().text_sm().text_color(rgb(0x52525b)).child(conn_txt))
                        .into_any_element()
                }
                BasikeSection::Macros => v_flex()
                    .gap(px(10.))
                    .child(div().text_base().text_color(rgb(0x18181b)).child("Macros"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x52525b))
                            .child("Pronto para gravação de sequências e atrasos."),
                    )
                    .into_any_element(),
            }
        };

        v_flex()
            .w(px(275.))
            .h_full()
            .p(px(18.))
            .gap(px(14.))
            .border_l_1()
            .border_color(rgb(0xe4e4e7))
            .bg(rgb(0xffffff))
            .child(content)
            .child(
                div()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(0xe4e4e7))
                    .text_xs()
                    .text_color(rgb(0x71717a))
                    .child(self.state.status_message.clone()),
            )
    }
}

impl Render for BasikeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parent = self.parent.clone();
        v_flex()
            .size_full()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x18181b))
            .child(
                h_flex()
                    .h(px(52.))
                    .px(px(16.))
                    .justify_between()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(0xe4e4e7))
                    .bg(rgb(0xffffff))
                    .child(
                        h_flex()
                            .gap(px(14.))
                            .items_center()
                            .child(
                                Button::new("basike-back")
                                    .label("< Dispositivos")
                                    .small()
                                    .with_variant(ButtonVariant::Secondary)
                                    .on_click(move |_, _, cx| {
                                        if let Some(p) = &parent {
                                            p.update(cx, |this, cx| {
                                                this.close_basike(cx);
                                            });
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(rgb(0x18181b))
                                    .child("Basike BA-KEY391"),
                            ),
                    )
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
                h_flex()
                    .flex_1().min_w_0()
                    .w_full()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(self.render_center(cx))
                    .child(self.render_inspector(cx)),
            )
    }
}
