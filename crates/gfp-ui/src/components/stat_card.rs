use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Tarjeta reutilizable para mostrar saldos, totales o métricas clave.
#[derive(IntoElement)]
pub struct StatCard {
    destacado: bool,
    label: SharedString,
    value: SharedString,
    hint: Option<SharedString>,
    hint_color: Option<Hsla>,
    icon: Option<IconName>,
}

impl StatCard {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            destacado: false,
            label: label.into(),
            value: value.into(),
            hint: None,
            hint_color: None,
            icon: None,
        }
    }

    pub fn destacado(mut self) -> Self {
        self.destacado = true;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn hint_color(mut self, color: Hsla) -> Self {
        self.hint_color = Some(color);
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl RenderOnce for StatCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let largo = self.value.chars().count();

        v_flex()
            .debug_selector(|| self.label.to_string())
            .min_w_0()
            .flex_grow(1.)
            .flex_basis(rems(13.25))
            .gap_2()
            .p_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(if self.destacado {
                theme.secondary
            } else {
                theme.background
            })
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(self.label),
                    )
                    .when_some(self.icon, |el, icon| {
                        el.child(Icon::new(icon).size_4().text_color(theme.muted_foreground))
                    }),
            )
            .child(
                div()
                    .text_xl()
                    .when(self.destacado && largo <= 12, |el| el.text_2xl())
                    .when(largo > 14, |el| el.text_base())
                    .when(largo > 18, |el| el.text_sm())
                    .font_semibold()
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.foreground)
                    .child(self.value),
            )
            .when_some(self.hint, |el, hint| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(self.hint_color.unwrap_or(theme.muted_foreground))
                        .child(hint),
                )
            })
    }
}
