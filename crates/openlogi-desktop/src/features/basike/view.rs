use std::path::PathBuf;

use gpui::{
    Context, Entity, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render, StatefulInteractiveElement, Styled, StyledImage, Window, prelude::FluentBuilder as _,
    div, img, px, rgb,
};
use gpui_kit::component::{
    Icon, IconName, Sizable as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex, v_flex,
};
use logibasike_basike::ConnectionKind;
use logibasike_basike::keymap::{FN1_DEFAULTS, KEYS};

use super::BasikePanelState;
use crate::app::AppView;

pub fn basike_image_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/features/basike/keyimg.png")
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
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x2563eb))
                        .child("Basike"),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .flex_1()
                .items_center()
                .justify_center()
                .child(
                    img(basike_image_path())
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
                    img(basike_image_path())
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
    app_view: Option<Entity<AppView>>,
}

impl BasikeView {
    pub fn new(app_view: Entity<AppView>) -> Self {
        Self {
            state: BasikePanelState::default(),
            tab: BasikeTab::Keys,
            selected_key: None,
            app_view: Some(app_view),
        }
    }

    pub fn set_app_view(&mut self, view: Entity<AppView>) {
        self.app_view = Some(view);
    }

    fn connection_badge_text(&self) -> &'static str {
        match self.state.connection {
            Some(ConnectionKind::Wired) => "USB",
            Some(ConnectionKind::Wireless24G) => "2.4 GHz",
            None => "Não detectado",
        }
    }

    fn connection_detail_text(&self) -> &'static str {
        match self.state.connection {
            Some(ConnectionKind::Wired) => "Cabo USB (258a:019d)",
            Some(ConnectionKind::Wireless24G) => "Dongle 2.4 GHz (258a:0150)",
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
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x18181b))
                            .child(title),
                    ),
            )
    }

    fn render_keys_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut keys_wrap = h_flex().w_full().min_w_0().flex_wrap().gap(px(5.));
        for (idx, k) in KEYS.iter().enumerate() {
            let selected = self.selected_key == Some(idx);
            let bg = if selected { 0x2563eb } else { 0xf4f4f5 };
            let fg = if selected { 0xffffff } else { 0x27272a };
            keys_wrap = keys_wrap.child(
                div()
                    .id(("basike-key", idx))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded_md()
                    .bg(rgb(bg))
                    .text_xs()
                    .text_color(rgb(fg))
                    .cursor_pointer()
                    .hover(move |s| {
                        if selected {
                            s.bg(rgb(0x1d4ed8))
                        } else {
                            s.bg(rgb(0xe4e4e7))
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_key = Some(idx);
                        cx.notify();
                    }))
                    .child(k.label),
            );
        }

        v_flex()
            .w_full()
            .min_w_0()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(24.))
            .child(
                // Teclado flutuando diretamente no fundo #f8f9fb (sem caixa branca!)
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .py(px(8.))
                    .child(
                        img(basike_image_path())
                            .w(px(620.))
                            .h(px(210.))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                Self::card("Teclas mapeadas (100 teclas · 39 atalhos FN1)", IconName::SquareTerminal)
                    .child(keys_wrap),
            )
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
            .child(
                // Prévia compacta e centralizada flutuando no fundo #f8f9fb
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .py(px(4.))
                    .child(
                        img(basike_image_path())
                            .w(px(500.))
                            .h(px(165.))
                            .object_fit(ObjectFit::Contain),
                    ),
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
                                Self::card("Modos de iluminação (17 efeitos)", IconName::Sun)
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
                                                                        == Some(logibasike_basike::ConnectionKind::Wired)
                                                                    {
                                                                        let _ = this.state.apply_live_color();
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
                                                if let Err(err) = this.state.apply_led() {
                                                    this.state.status_message = format!("Erro: {err}");
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("rgb-live-btn")
                                            .w_full()
                                            .with_variant(ButtonVariant::Ghost)
                                            .label("Prévia cor ao vivo (USB)")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Err(err) = this.state.apply_live_color() {
                                                    this.state.status_message = format!("Erro: {err}");
                                                }
                                                cx.notify();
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
                                            .child("Protocolo real capturado: relógio via cmd 0x0b (14B) e imagem de 64.800 bytes via 0x0d → 127× 0x0c → 0x0d."),
                                    )
                                    .child(
                                        h_flex()
                                            .pt(px(8.))
                                            .gap(px(10.))
                                            .child(
                                                Button::new("basike-tft-clock-btn")
                                                    .small()
                                                    .label("Sincronizar relógio")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if let Err(err) = this.state.sync_screen_clock_now() {
                                                            this.state.status_message = format!("Erro relógio: {err}");
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                Button::new("basike-tft-grad-btn")
                                                    .small()
                                                    .label("Enviar imagem teste (gradiente)")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if let Err(err) = this.state.upload_test_gradient_to_screen() {
                                                            this.state.status_message = format!("Erro TFT: {err}");
                                                        }
                                                        cx.notify();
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
        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(16.))
            .child(
                Self::card("Editor de Macros", IconName::LayoutDashboard)
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_sm()
                            .text_color(rgb(0x3f3f46))
                            .child("Protocolo real capturado: cmd 0x05 grava a macro na memória interna (nome UTF-16LE + eventos de 4 bytes) e cmd 0x03 vincula a macro na tecla."),
                    )
                    .child(
                        h_flex()
                            .pt(px(8.))
                            .gap(px(10.))
                            .child(
                                Button::new("basike-macro-test-btn")
                                    .small()
                                    .label("Gravar macro teste (\"oi\")")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let events = [
                                            (50u16, false, 0x12u8), // o down
                                            (50u16, true, 0x12u8),  // o up
                                            (50u16, false, 0x0cu8), // i down
                                            (50u16, true, 0x0cu8),  // i up
                                        ];
                                        if let Err(err) = this.state.upload_macro("oi", &events) {
                                            this.state.status_message = format!("Erro macro: {err}");
                                        }
                                        cx.notify();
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
        let selected_slot = self.selected_key.and_then(|i| KEYS.get(i)).map(|k| k.led_index);
        let content = match self.selected_key.and_then(|i| KEYS.get(i)) {
            Some(k) => {
                let fn_text = FN1_DEFAULTS
                    .iter()
                    .find(|f| f.key_id == k.id)
                    .map(|f| format!("tipo=0x{:02x} · código=0x{:02x}", f.action_type, f.code))
                    .unwrap_or_else(|| "Nenhum atalho FN1 padrão".to_string());
                let slot = k.led_index;
                let remap_btn = |id: &'static str, lbl: &'static str, entry: [u8; 4]| {
                    Button::new(id)
                        .small()
                        .label(lbl)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Err(err) = this.state.remap_key_slot(slot as usize, entry, lbl) {
                                this.state.status_message = format!("Erro remap: {err}");
                            }
                            cx.notify();
                        }))
                };
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_base()
                            .text_color(rgb(0x18181b))
                            .child(k.label),
                    )
                    .child(Self::kv_row("Índice LED / Slot", format!("{}", k.led_index)))
                    .child(Self::kv_row("Retângulo", format!("({}, {})", k.rect.0, k.rect.1)))
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .pt(px(4.))
                            .gap(px(4.))
                            .child(div().text_xs().text_color(rgb(0x64748b)).child("Ação FN1 padrão"))
                            .child(div().text_sm().text_color(rgb(0x18181b)).child(fn_text)),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .pt(px(8.))
                            .border_t_1()
                            .border_color(rgb(0xf4f4f5))
                            .gap(px(6.))
                            .child(div().text_xs().text_color(rgb(0x64748b)).child("Trocar tecla para:"))
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .child(remap_btn("rm-esc", "Esc", [0x00, 0x00, 0x00, 0x29]))
                                    .child(remap_btn("rm-enter", "Enter", [0x00, 0x00, 0x00, 0x28]))
                                    .child(remap_btn("rm-del", "Delete", [0x00, 0x00, 0x00, 0x4c]))
                                    .child(remap_btn("rm-f11", "F11", [0x00, 0x00, 0x00, 0x44]))
                                    .child(remap_btn("rm-f12", "F12", [0x00, 0x00, 0x00, 0x45]))
                                    .child(remap_btn("rm-space", "Espaço", [0x00, 0x00, 0x00, 0x2c]))
                                    .child(remap_btn("rm-off", "Desativar", [0x00, 0x00, 0x00, 0x00]))
                                    .child(remap_btn("rm-mac", "Macro \"oi\"", [0x03, 0x01, 0x01, 0x00])),
                            ),
                    )
            }
            None => v_flex().w_full().min_w_0().child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(rgb(0x64748b))
                    .child("Selecione uma tecla no painel central para ver o índice do LED e remapear."),
            ),
        };

        let _ = selected_slot;
        v_flex()
            .w(px(260.))
            .flex_shrink_0()
            .h_full()
            .p(px(20.))
            .gap(px(14.))
            .bg(rgb(0xffffff))
            .border_l_1()
            .border_color(rgb(0xe4e4e7))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x18181b))
                    .child("Inspetor de teclas"),
            )
            .child(content)
            .child(
                Button::new("basike-keymap-reset-btn")
                    .small()
                    .label("Restaurar padrão ABNT2")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Err(err) = this.state.reset_keymap_default() {
                            this.state.status_message = format!("Erro ao restaurar: {err}");
                        }
                        cx.notify();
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                                        if let Some(av) = &app_view {
                                            av.update(cx, |this, cx| {
                                                this.close_basike(cx);
                                            });
                                        }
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(err) = this.state.refresh_device() {
                                            this.state.status_message = format!("Erro: {err}");
                                        }
                                        cx.notify();
                                    })),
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
                            .child(self.sidebar_item("tab-keys", "Teclas / FN1", IconName::SquareTerminal, BasikeTab::Keys, cx))
                            .child(self.sidebar_item("tab-rgb", "Iluminação RGB", IconName::Sun, BasikeTab::Rgb, cx))
                            .child(self.sidebar_item("tab-screen", "Telinha TFT", IconName::LayoutDashboard, BasikeTab::Screen, cx))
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
