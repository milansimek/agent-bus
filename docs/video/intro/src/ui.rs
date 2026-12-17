//! Commercial Launch Design System for `agent-bus`.
//!
//! Palette alternates Warm Studio Porcelain, Electric Cobalt, Pure Obsidian,
//! and Deep Highland Emerald so every act has an unmistakable visual identity.
//!
//! HARD UI RULES:
//! - ZERO bottom progress bar.
//! - ZERO corner scene numbers or labels.
//! - ZERO decorative colored side/top/bottom accent bars on any card, panel, or banner.
//!   Use clean uniform hairline borders, surface tints, subtle depth shadows, and status pills.
//! - Every text element is >= 28px at 1920x1080.

use fframes::{Rotate, Scale, Svgr, Transform};

pub const FONT_SANS: &str = "Inter";
pub const FONT_MONO: &str = "JetBrains Mono";

// ---- Warm Studio Porcelain (Act 1A & Act 4 Slam 1) ----
pub const PORCELAIN: &str = "#F6F5F0";
pub const WHITE: &str = "#FFFFFF";
pub const LIGHT_BORDER: &str = "#D6D3C8";

// ---- Electric Cobalt (Act 1B Aperture & Act 4 Slam 2) ----
pub const COBALT_ELECTRIC: &str = "#1E44D8";
pub const COBALT_LIGHT: &str = "#60A5FA";
pub const COBALT_CYAN: &str = "#38BDF8";
pub const COBALT_PALE: &str = "#DBEAFE";
pub const COBALT_SOFT_DARK: &str = "#132347";

// ---- Pure Obsidian (Act 2 Local Mode & Act 5 Finale) ----
pub const OBSIDIAN: &str = "#07090E";
pub const DARK_CARD_BG: &str = "#0E1422";
pub const DARK_CARD_HEADER: &str = "#131B2E";
pub const DARK_WELL: &str = "#090E19";
pub const DARK_BORDER: &str = "#24324E";
pub const DARK_BORDER_STRONG: &str = "#34486E";

// ---- Deep Highland Emerald (Act 3 Tailnet Mode & Act 4 Slam 3) ----
pub const EMERALD_DEEP: &str = "#062E28";
pub const EMERALD_CARD: &str = "#0A3A32";
pub const EMERALD_WELL: &str = "#062620";
pub const EMERALD_BORDER: &str = "#1E6B5B";
pub const EMERALD_MINT: &str = "#34D399";
pub const EMERALD_PALE: &str = "#A7F3D0";
pub const EMERALD_SOFT_DARK: &str = "#0C3328";

// ---- Inks & Semantic Accents ----
pub const INK_DARK: &str = "#0B101B";
pub const INK_LIGHT: &str = "#F8FAFC";
pub const INK_LIGHT_MUTED: &str = "#94A3B8";
pub const AMBER: &str = "#F59E0B";
pub const AMBER_SOFT_DARK: &str = "#30210A";
pub const VIOLET: &str = "#A78BFA";

/// Shared global `<defs>` with gradients, subtle grids, and optical Gaussian SVG filters.
pub fn global_defs<'a>() -> Svgr<'a> {
    fframes::svgr!(
        <defs>
            <radialGradient id="ab_porcelain_stage" cx="50%" cy="34%" r="72%">
                <stop offset="0%" stop-color="#FCFBF7" />
                <stop offset="68%" stop-color="#F6F5F0" />
                <stop offset="100%" stop-color="#EAE7DE" />
            </radialGradient>

            <radialGradient id="ab_cobalt_stage" cx="50%" cy="34%" r="74%">
                <stop offset="0%" stop-color="#2D5AF2" />
                <stop offset="56%" stop-color="#1E44D8" />
                <stop offset="100%" stop-color="#1430A3" />
            </radialGradient>

            <radialGradient id="ab_emerald_stage" cx="50%" cy="42%" r="70%">
                <stop offset="0%" stop-color="#0C4A3E" />
                <stop offset="56%" stop-color="#062E28" />
                <stop offset="100%" stop-color="#031C18" />
            </radialGradient>

            <linearGradient id="ab_bus_rail_dark" x1="30" y1="0" x2="98" y2="0" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stop-color="#60A5FA" />
                <stop offset="50%" stop-color="#38BDF8" />
                <stop offset="100%" stop-color="#34D399" />
            </linearGradient>

            <linearGradient id="ab_bus_rail_light" x1="30" y1="0" x2="98" y2="0" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stop-color="#1E44D8" />
                <stop offset="100%" stop-color="#0EA5E9" />
            </linearGradient>

            <linearGradient id="ab_emblem_dark" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stop-color="#1B2A4A" />
                <stop offset="100%" stop-color="#0D1526" />
            </linearGradient>

            <linearGradient id="ab_pkt_cyan" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stop-color="#38BDF8" stop-opacity="0.0" />
                <stop offset="65%" stop-color="#38BDF8" stop-opacity="0.88" />
                <stop offset="100%" stop-color="#FFFFFF" stop-opacity="1.0" />
            </linearGradient>

            <linearGradient id="ab_pkt_mint" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stop-color="#34D399" stop-opacity="0.0" />
                <stop offset="65%" stop-color="#34D399" stop-opacity="0.90" />
                <stop offset="100%" stop-color="#FFFFFF" stop-opacity="1.0" />
            </linearGradient>

            <pattern id="ab_porcelain_grid" width="60" height="60" patternUnits="userSpaceOnUse">
                <path d="M 60 0 L 0 0 0 60" fill="none" stroke="#C8C4B6" stroke-width="0.9" stroke-opacity="0.34" />
            </pattern>

            <pattern id="ab_dark_grid" width="64" height="64" patternUnits="userSpaceOnUse">
                <path d="M 64 0 L 0 0 0 64" fill="none" stroke="#60A5FA" stroke-width="0.8" stroke-opacity="0.10" />
            </pattern>

            // 3D Depth-of-Field optical bokeh filters for Act 3 focus-rack
            <filter id="ab_dof_mid" x="-35%" y="-35%" width="170%" height="170%">
                <feGaussianBlur stdDeviation="4.5" />
            </filter>
            <filter id="ab_dof_far" x="-45%" y="-45%" width="190%" height="190%">
                <feGaussianBlur stdDeviation="10.0" />
            </filter>

            // Directional horizontal motion blur for Act 3 whip-pan cut
            <filter id="ab_whip_blur" x="-25%" y="-10%" width="150%" height="120%">
                <feGaussianBlur stdDeviation="28 0" />
            </filter>
        </defs>
    )
}

/// Camera rig wrapping a subtree with clean scale, rotation, and pan around `(pivot_x, pivot_y)`.
pub fn camera_rig<'a>(
    pivot_x: f32,
    pivot_y: f32,
    scale: f32,
    rot_deg: f32,
    pan_x: f32,
    pan_y: f32,
    children: Svgr<'a>,
) -> Svgr<'a> {
    fframes::svgr!(
        <g transform={Transform {
            translate_x: (pivot_x + pan_x) as f64,
            translate_y: (pivot_y + pan_y) as f64,
            rotate: Rotate { angle: rot_deg as f64, origin: None },
            scale: Scale { x: scale as f64, y: scale as f64 },
            ..Default::default()
        }}>
            <g transform={Transform::translate(-pivot_x, -pivot_y)}>
                {children}
            </g>
        </g>
    )
}

/// Glowing two-way `agent-bus` mark centered at `(cx, cy)`.
/// `inverted = true`: crisp white badge with Cobalt/Cyan rails (for Cobalt aperture / tunnel).
/// `inverted = false`: sculpted dark obsidian badge with glowing Cyan/Mint rails (for Obsidian finale).
pub fn bus_emblem<'a>(cx: f32, cy: f32, size: f32, inverted: bool) -> Svgr<'a> {
    let s = (size / 128.0) as f64;
    let badge_fill = if inverted { WHITE } else { "url(#ab_emblem_dark)" };
    let badge_stroke = if inverted { COBALT_PALE } else { COBALT_CYAN };
    let rail_stroke = if inverted { "url(#ab_bus_rail_light)" } else { "url(#ab_bus_rail_dark)" };
    let right_accent = if inverted { "#0EA5E9" } else { EMERALD_MINT };
    let left_accent = if inverted { COBALT_ELECTRIC } else { COBALT_LIGHT };

    fframes::svgr!(
        <g transform={Transform {
            translate_x: cx as f64,
            translate_y: cy as f64,
            scale: Scale { x: s, y: s },
            ..Default::default()
        }}>
            <g transform={Transform::translate(-64.0, -64.0)}>
                // Subtle drop shadow
                <rect x="4" y="12" width="120" height="120" rx="30" fill="#02050D" opacity="0.32" />
                // Uniform hairline bordered badge
                <rect x="4" y="4" width="120" height="120" rx="30" fill={badge_fill} stroke={badge_stroke} stroke-opacity="0.65" stroke-width="2.2" />
                // Upper forward signal rail (->)
                <line x1="34" y1="48" x2="94" y2="48" stroke={rail_stroke} stroke-width="5.5" stroke-linecap="round" />
                <path d="M 81 36 L 95 48 L 81 60" fill="none" stroke={right_accent} stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" />
                <circle cx="30" cy="48" r="8" fill={left_accent} />
                // Lower return signal rail (<-)
                <line x1="34" y1="80" x2="94" y2="80" stroke={rail_stroke} stroke-width="5.5" stroke-linecap="round" opacity="0.86" />
                <path d="M 47 68 L 33 80 L 47 92" fill="none" stroke={left_accent} stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" />
                <circle cx="98" cy="80" r="8" fill={right_accent} />
            </g>
        </g>
    )
}

/// Clean studio card with layered depth shadow and uniform hairline border (ZERO colored side bars!).
pub fn studio_card<'a>(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rx: f32,
    fill: &'a str,
    stroke: &'a str,
    stroke_w: f32,
) -> Svgr<'a> {
    fframes::svgr!(
        <g>
            <rect x={x} y={y + 20.0} width={w} height={h} rx={rx} fill="#02040A" opacity="0.54" />
            <rect x={x} y={y + 8.0} width={w} height={h} rx={rx} fill="#02040A" opacity="0.32" />
            <rect x={x} y={y} width={w} height={h} rx={rx} fill={fill} stroke={stroke} stroke-width={stroke_w} />
        </g>
    )
}

/// Clean rounded status pill (minimum font size 28px!) with uniform hairline border and optional dot.
#[allow(clippy::too_many_arguments)]
pub fn status_pill<'a>(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    bg: &'a str,
    border: &'a str,
    text_color: &'a str,
    label: &'a str,
    dot_color: Option<&'a str>,
    font_size: f32,
    mono: bool,
) -> Svgr<'a> {
    let fs = font_size.max(28.0);
    let r = h * 0.5;
    let text_x = if dot_color.is_some() {
        x + 48.0
    } else {
        x + w * 0.5
    };
    let anchor = if dot_color.is_some() { "start" } else { "middle" };
    let baseline_y = y + h * 0.5 + fs * 0.35;
    let family = if mono { FONT_MONO } else { FONT_SANS };
    let weight = if mono { "700" } else { "600" };
    let dot_el = dot_color.map(|dc| {
        fframes::svgr!(<circle cx={x + 26.0} cy={y + h * 0.5} r="7.5" fill={dc} />)
    });

    fframes::svgr!(
        <g>
            <rect x={x} y={y} width={w} height={h} rx={r} fill={bg} stroke={border} stroke-width="1.6" />
            {dot_el}
            <text
                x={text_x}
                y={baseline_y}
                text-anchor={anchor}
                font-family={family}
                font-weight={weight}
                font-size={fs}
                fill={text_color}
            >{label}</text>
        </g>
    )
}
