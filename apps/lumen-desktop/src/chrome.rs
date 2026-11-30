//! Quiet desktop chrome; application terminal colors stay under the TUI's control.
use iced::{
    widget::{button, container},
    Border, Color, Shadow, Theme, Vector,
};

pub const BASE: Color = Color::from_rgb8(20, 24, 27);
pub const SURFACE: Color = Color::from_rgb8(27, 33, 38);
pub const RAISED: Color = Color::from_rgb8(37, 46, 52);
pub const LINE: Color = Color::from_rgb8(49, 61, 68);
pub const TEXT: Color = Color::from_rgb8(219, 228, 231);
pub const MUTED: Color = Color::from_rgb8(145, 163, 174);
pub const ACCENT: Color = Color::from_rgb8(154, 194, 176);

pub fn theme() -> Theme {
    static THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
    THEME
        .get_or_init(|| {
            Theme::custom(
                "Lumen / graphite",
                iced::theme::Palette {
                    background: BASE,
                    text: TEXT,
                    primary: ACCENT,
                    success: ACCENT,
                    warning: Color::from_rgb8(217, 185, 123),
                    danger: Color::from_rgb8(216, 142, 142),
                },
            )
        })
        .clone()
}
pub fn bar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        text_color: Some(MUTED),
        ..Default::default()
    }
}
pub fn tab(_: &Theme, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if active || hovered { RAISED } else { SURFACE }.into()),
        text_color: if active { TEXT } else { MUTED },
        border: Border {
            color: if active { LINE } else { Color::TRANSPARENT },
            width: 1.,
            radius: 6.into(),
        },
        ..Default::default()
    }
}
pub fn quiet(theme: &Theme, status: button::Status) -> button::Style {
    tab(theme, status, false)
}
pub fn control(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = tab(theme, status, true);
    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        style.border.color = ACCENT;
    }
    style
}
pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        text_color: Some(TEXT),
        border: Border {
            color: LINE,
            width: 1.,
            radius: 12.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0., 0., 0., 0.35),
            offset: Vector::new(0., 12.),
            blur_radius: 32.,
        },
        ..Default::default()
    }
}
pub fn pane(floating: bool, focused: bool) -> container::Style {
    container::Style {
        background: Some(BASE.into()),
        border: Border {
            color: if focused {
                Color::from_rgb8(87, 125, 117)
            } else {
                LINE
            },
            width: 1.,
            radius: if floating { 8.into() } else { 0.into() },
        },
        shadow: if floating {
            Shadow {
                color: Color::from_rgba(0., 0., 0., 0.4),
                offset: Vector::new(0., 10.),
                blur_radius: 28.,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}
