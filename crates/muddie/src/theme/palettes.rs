//! The themes, each a palette for the interface and the MUD's text, and
//! the other palettes the MUD's text can have.

use super::*;

pub(super) const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn dark_scrim() -> Color32 {
    Color32::from_black_alpha(150)
}

const fn light_scrim() -> Color32 {
    Color32::from_black_alpha(70)
}

const fn categorical_from(terminal: [Color32; 16]) -> [Color32; 6] {
    [
        terminal[4],
        terminal[5],
        terminal[6],
        terminal[2],
        terminal[3],
        terminal[1],
    ]
}

const fn syntax_from(comment: Color32, terminal: [Color32; 16]) -> SyntaxPalette {
    SyntaxPalette {
        comment,
        string: terminal[2],
        number: terminal[3],
        keyword: terminal[5],
        constant: terminal[6],
        call: terminal[4],
        escape: terminal[6],
    }
}

/// The default: neutral charcoal surfaces with a crisp blue accent (`#7aa5ff`)
/// and subdued chrome so the MUD's own output remains the focus.
pub(super) const DARK: Theme = {
    let terminal = [
        rgb(0x3a3a3d),
        rgb(0xe07a7f),
        rgb(0x8cc98a),
        rgb(0xd9bd7c),
        rgb(0x7fa8d6),
        rgb(0xb596cf),
        rgb(0x6fbfc4),
        rgb(0xc8c8cb),
        rgb(0x6c6c70),
        rgb(0xf0949a),
        rgb(0xa6dca3),
        rgb(0xecd49a),
        rgb(0x9cc0ea),
        rgb(0xcbb0e2),
        rgb(0x8dd6da),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x6c6c70);
    let accent = rgb(0x7aa5ff);
    Theme {
        dark: true,
        background: rgb(0x141415),
        surface: rgb(0x1f1f21),
        field: rgb(0x19191b),
        raised: rgb(0x2d2d30),
        hover: rgb(0x3a3a3e),
        border: rgb(0x2f2f32),
        text: rgb(0xe8e8e8),
        text_dim: rgb(0xa1a1a4),
        text_faint,
        accent,
        on_accent: rgb(0x0c1424),
        good: rgb(0x7cc68d),
        warning: rgb(0xd9bd7c),
        danger: rgb(0xe5737a),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// Mocha, after the Catppuccin palette: soft, warm darks and pastel
/// colours, with mauve as the accent.
pub(super) const MOCHA: Theme = {
    let terminal = [
        rgb(0x45475a),
        rgb(0xf38ba8),
        rgb(0xa6e3a1),
        rgb(0xf9e2af),
        rgb(0x89b4fa),
        rgb(0xf5c2e7),
        rgb(0x94e2d5),
        rgb(0xbac2de),
        rgb(0x585b70),
        rgb(0xf5a2ba),
        rgb(0xb9ecb5),
        rgb(0xfbebc6),
        rgb(0xa5c6fb),
        rgb(0xf8d4ee),
        rgb(0xaeeadf),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x6c7086);
    let accent = rgb(0xcba6f7);
    Theme {
        dark: true,
        background: rgb(0x11111b),
        surface: rgb(0x1e1e2e),
        field: rgb(0x181825),
        raised: rgb(0x313244),
        hover: rgb(0x45475a),
        border: rgb(0x2b2c3f),
        text: rgb(0xcdd6f4),
        text_dim: rgb(0xa6adc8),
        text_faint,
        accent,
        on_accent: rgb(0x1e1e2e),
        good: rgb(0xa6e3a1),
        warning: rgb(0xf9e2af),
        danger: rgb(0xf38ba8),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// Dusk: the blue-violet of a sky after sunset, with the amber of the
/// last light as the one accent. The chrome is the lighter tone, and what
/// is read or typed sits in darker wells.
pub(super) const DUSK: Theme = {
    let terminal = [
        rgb(0x2c2f45),
        rgb(0xf0767e),
        rgb(0x8fd68a),
        rgb(0xebc983),
        rgb(0x6fb1f5),
        rgb(0xc792ea),
        rgb(0x63c7d1),
        rgb(0xcfd2d9),
        rgb(0x6d717b),
        rgb(0xff8b94),
        rgb(0xaeeb9c),
        rgb(0xffdd93),
        rgb(0x8fc8ff),
        rgb(0xe0a8fa),
        rgb(0x8ae3ec),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x71759a);
    let accent = rgb(0xf6ad63);
    Theme {
        dark: true,
        background: rgb(0x11121b),
        surface: rgb(0x222436),
        field: rgb(0x1a1c2a),
        raised: rgb(0x2c2f45),
        hover: rgb(0x383c57),
        border: rgb(0x33364e),
        text: rgb(0xe9eaf4),
        text_dim: rgb(0xa9acc6),
        text_faint,
        accent,
        on_accent: rgb(0x2a1a08),
        good: rgb(0x7ddba0),
        warning: rgb(0xebc983),
        danger: rgb(0xff7d8a),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// After the Tokyo Night palette: deep blues with a blue accent.
pub(super) const TOKYO_NIGHT: Theme = {
    let terminal = [
        rgb(0x414868),
        rgb(0xf7768e),
        rgb(0x9ece6a),
        rgb(0xe0af68),
        rgb(0x7aa2f7),
        rgb(0xbb9af7),
        rgb(0x7dcfff),
        rgb(0xa9b1d6),
        rgb(0x565f89),
        rgb(0xff899d),
        rgb(0xb9f27c),
        rgb(0xfaba4a),
        rgb(0x8db0ff),
        rgb(0xc7a9ff),
        rgb(0xa4daff),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x565f89);
    let accent = rgb(0x7aa2f7);
    Theme {
        dark: true,
        background: rgb(0x16161e),
        surface: rgb(0x1f2335),
        field: rgb(0x1a1b26),
        raised: rgb(0x292e42),
        hover: rgb(0x343a55),
        border: rgb(0x2a2f45),
        text: rgb(0xc0caf5),
        text_dim: rgb(0xa9b1d6),
        text_faint,
        accent,
        on_accent: rgb(0x16161e),
        good: rgb(0x9ece6a),
        warning: rgb(0xe0af68),
        danger: rgb(0xf7768e),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// After the Nord palette: cool blue-greys with a frost accent.
pub(super) const NORD: Theme = {
    let terminal = [
        rgb(0x4c566a),
        rgb(0xbf616a),
        rgb(0xa3be8c),
        rgb(0xebcb8b),
        rgb(0x81a1c1),
        rgb(0xb48ead),
        rgb(0x88c0d0),
        rgb(0xe5e9f0),
        rgb(0x616e88),
        rgb(0xd0737d),
        rgb(0xb4cf9c),
        rgb(0xf0d8a4),
        rgb(0x93b4d4),
        rgb(0xc6a2bf),
        rgb(0x8fbcbb),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x7b88a1);
    let accent = rgb(0x88c0d0);
    Theme {
        dark: true,
        background: rgb(0x242933),
        surface: rgb(0x2e3440),
        field: rgb(0x2a303b),
        raised: rgb(0x3b4252),
        hover: rgb(0x434c5e),
        border: rgb(0x394050),
        text: rgb(0xeceff4),
        text_dim: rgb(0xc2c9d6),
        text_faint,
        accent,
        on_accent: rgb(0x2e3440),
        good: rgb(0xa3be8c),
        warning: rgb(0xebcb8b),
        danger: rgb(0xe88b94),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// Neutral greys with a blue accent, for those who want no tint.
pub(super) const GRAPHITE: Theme = {
    let terminal = [
        rgb(0x3a3a40),
        rgb(0xf0767e),
        rgb(0x8fd68a),
        rgb(0xebc983),
        rgb(0x6fb1f5),
        rgb(0xc792ea),
        rgb(0x63c7d1),
        rgb(0xcfd2d9),
        rgb(0x6d717b),
        rgb(0xff8b94),
        rgb(0xaeeb9c),
        rgb(0xffdd93),
        rgb(0x8fc8ff),
        rgb(0xe0a8fa),
        rgb(0x8ae3ec),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0x6e6e77);
    let accent = rgb(0x5b9dff);
    Theme {
        dark: true,
        background: rgb(0x161618),
        surface: rgb(0x232326),
        field: rgb(0x1c1c1f),
        raised: rgb(0x2e2e33),
        hover: rgb(0x3a3a40),
        border: rgb(0x323237),
        text: rgb(0xededf0),
        text_dim: rgb(0xa5a5ad),
        text_faint,
        accent,
        on_accent: rgb(0x0b1424),
        good: rgb(0x3ecf8e),
        warning: rgb(0xebc983),
        danger: rgb(0xff6369),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

pub(super) const LIGHT: Theme = {
    let terminal = [
        rgb(0x1d1d1f),
        rgb(0xc4323f),
        rgb(0x2f8a3b),
        rgb(0x946500),
        rgb(0x1f66c9),
        rgb(0x9340b8),
        rgb(0x12808e),
        rgb(0x596079),
        rgb(0x7c8399),
        rgb(0xe0404e),
        rgb(0x3ba348),
        rgb(0xb88300),
        rgb(0x2f7ee6),
        rgb(0xad55d6),
        rgb(0x1a9aab),
        rgb(0x2b3046),
    ];
    let text_faint = rgb(0x9a9ba3);
    let accent = rgb(0x0a6cff);
    Theme {
        dark: false,
        background: rgb(0xffffff),
        surface: rgb(0xf5f5f7),
        field: rgb(0xffffff),
        raised: rgb(0xe9e9ed),
        hover: rgb(0xdddde3),
        border: rgb(0xdcdce1),
        text: rgb(0x1d1d1f),
        text_dim: rgb(0x62636b),
        text_faint,
        accent,
        on_accent: rgb(0xffffff),
        good: rgb(0x147044),
        warning: rgb(0x825700),
        danger: rgb(0xb81d26),
        focus_ring: accent,
        scrim: light_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

pub(super) const CONTRAST: Theme = {
    let terminal = [
        rgb(0x000000),
        rgb(0xff5555),
        rgb(0x55ff55),
        rgb(0xffff55),
        rgb(0x7aa7ff),
        rgb(0xff77ff),
        rgb(0x55ffff),
        rgb(0xffffff),
        rgb(0xaaaaaa),
        rgb(0xff8888),
        rgb(0x88ff88),
        rgb(0xffff88),
        rgb(0xa5c3ff),
        rgb(0xffaaff),
        rgb(0x88ffff),
        rgb(0xffffff),
    ];
    let text_faint = rgb(0xcccccc);
    let accent = rgb(0xffe600);
    Theme {
        dark: true,
        background: rgb(0x000000),
        surface: rgb(0x000000),
        field: rgb(0x000000),
        raised: rgb(0x1c1c1c),
        hover: rgb(0x333333),
        border: rgb(0xffffff),
        text: rgb(0xffffff),
        text_dim: rgb(0xe6e6e6),
        text_faint,
        accent,
        on_accent: rgb(0x000000),
        good: rgb(0x55ff55),
        warning: rgb(0xffff55),
        danger: rgb(0xff5555),
        focus_ring: accent,
        scrim: dark_scrim(),
        shadow_color: Color32::BLACK,
        categorical: categorical_from(terminal),
        syntax: syntax_from(text_faint, terminal),
        terminal,
    }
};

/// Saturated colours for the MUD's text, as a game's are meant to look.
pub(super) const VIVID: [Color32; 16] = [
    rgb(0x45454a),
    rgb(0xff5555),
    rgb(0x50fa7b),
    rgb(0xffd54a),
    rgb(0x4aa5ff),
    rgb(0xff5fd2),
    rgb(0x3fe8e8),
    rgb(0xe6e6e6),
    rgb(0x7a7a80),
    rgb(0xff7b7b),
    rgb(0x7dffa0),
    rgb(0xffe680),
    rgb(0x7cc0ff),
    rgb(0xff8ee0),
    rgb(0x7ff5f5),
    rgb(0xffffff),
];

/// The plain colours of a terminal, as xterm has them.
pub(super) const CLASSIC: [Color32; 16] = [
    rgb(0x000000),
    rgb(0xcd0000),
    rgb(0x00cd00),
    rgb(0xcdcd00),
    rgb(0x0000ee),
    rgb(0xcd00cd),
    rgb(0x00cdcd),
    rgb(0xe5e5e5),
    rgb(0x7f7f7f),
    rgb(0xff0000),
    rgb(0x00ff00),
    rgb(0xffff00),
    rgb(0x5c5cff),
    rgb(0xff00ff),
    rgb(0x00ffff),
    rgb(0xffffff),
];
