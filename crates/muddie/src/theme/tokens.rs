//! Design tokens: radii, spacing, typography roles, and elevation frames.
//!
//! These are the single source of truth for visual geometry, type scale,
//! and surface framing across the interface.

use eframe::egui::{Color32, CornerRadius, Frame, Margin, Shadow, Stroke};

use super::{Theme, Weight, font};

/// Corner radius scale, in logical points.
pub const RADIUS_XS: u8 = 4;
pub const RADIUS_SM: u8 = 6;
pub const RADIUS_MD: u8 = 8;
pub const RADIUS_LG: u8 = 12;
pub const RADIUS_XL: u8 = 14;
pub const RADIUS_PILL: u8 = u8::MAX;

/// Spacing scale, in logical points.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 6.0;
pub const SPACE_MD: f32 = 8.0;
pub const SPACE_LG: f32 = 12.0;
pub const SPACE_XL: f32 = 16.0;
pub const SPACE_2XL: f32 = 28.0;

/// Focus ring geometry, shared by all custom interactive widgets.
pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_OFFSET: f32 = 2.0;

/// A [`CornerRadius`] from a radius token.
pub const fn corner(radius: u8) -> CornerRadius {
    CornerRadius::same(radius)
}

/// Semantic typography role helpers.
pub mod text {
    use eframe::egui::FontId;

    use super::{Weight, font};

    /// Display heading, e.g. app title in About.
    pub fn display() -> FontId {
        font(Weight::Semibold, 26.0)
    }

    /// Page or section title.
    pub fn title() -> FontId {
        font(Weight::Semibold, 20.0)
    }

    /// Modal dialog title.
    pub fn dialog_title() -> FontId {
        font(Weight::Semibold, 17.0)
    }

    /// Standard body copy.
    pub fn body() -> FontId {
        font(Weight::Regular, 13.5)
    }

    /// Emphasized body copy (e.g. list item titles, active nav items).
    pub fn body_medium() -> FontId {
        font(Weight::Medium, 13.5)
    }

    /// Strong body copy (e.g. card headings).
    pub fn body_semibold() -> FontId {
        font(Weight::Semibold, 13.5)
    }

    /// Control and button labels.
    pub fn label() -> FontId {
        font(Weight::Medium, 13.0)
    }

    /// Secondary labels, helper text, and descriptions.
    pub fn caption() -> FontId {
        font(Weight::Regular, 12.0)
    }

    /// Compact medium labels (e.g. tabs, chips, shortcuts).
    pub fn caption_medium() -> FontId {
        font(Weight::Medium, 12.0)
    }

    /// Uppercase section captions, badges, and micro pills.
    pub fn micro() -> FontId {
        font(Weight::Medium, 11.0)
    }

    /// Code editor and monospaced controls.
    pub fn code() -> FontId {
        FontId::monospace(13.0)
    }

    /// Compact monospaced text (line numbers, timestamps).
    pub fn code_small() -> FontId {
        FontId::monospace(11.5)
    }
}

/// Elevation shadows and reusable [`Frame`] builders.
pub mod frame {
    use super::*;

    /// A theme-aware elevation shadow, scaling alpha for dark vs light themes.
    pub fn shadow(
        theme: &Theme,
        offset_y: i8,
        blur: u8,
        dark_alpha: u8,
        light_alpha: u8,
    ) -> Shadow {
        let alpha = if theme.dark { dark_alpha } else { light_alpha };
        let base = theme.shadow_color;
        Shadow {
            offset: [0, offset_y],
            blur,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha),
        }
    }

    /// Base panel or window surface.
    #[allow(dead_code)]
    pub fn surface(theme: &Theme) -> Frame {
        Frame::new()
            .fill(theme.surface)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(corner(RADIUS_LG))
    }

    /// Elevated content card (e.g. settings groups and section cards).
    pub fn card(theme: &Theme) -> Frame {
        Frame::new()
            .fill(theme.field)
            .corner_radius(corner(RADIUS_LG))
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 12,
                bottom: 14,
            })
    }

    /// Recessed box set into its surroundings with `fill`.
    pub fn inset(fill: Color32) -> Frame {
        Frame::new()
            .fill(fill)
            .corner_radius(corner(RADIUS_MD))
            .inner_margin(Margin::symmetric(12, 8))
    }

    /// Floating popover or menu container.
    #[allow(dead_code)]
    pub fn popover(theme: &Theme) -> Frame {
        Frame::new()
            .fill(theme.surface)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(corner(RADIUS_MD))
            .inner_margin(Margin::same(SPACE_SM as i8))
            .shadow(shadow(theme, 6, 18, 110, 40))
    }

    /// Modal dialog container with deep elevation shadow.
    pub fn modal(theme: &Theme) -> Frame {
        Frame::new()
            .fill(theme.surface)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(corner(RADIUS_XL))
            .inner_margin(Margin::same(22))
            .shadow(shadow(theme, 16, 48, 150, 60))
    }

    /// Floating toast notification container.
    pub fn toast(theme: &Theme, problem: bool) -> Frame {
        let edge = if problem { theme.danger } else { theme.border };
        Frame::new()
            .fill(theme.raised)
            .stroke(Stroke::new(1.0, edge))
            .corner_radius(corner(RADIUS_MD))
            .inner_margin(Margin::symmetric(14, 10))
            .shadow(shadow(theme, 4, 16, 110, 40))
    }
}
