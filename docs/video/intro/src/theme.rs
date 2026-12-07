use std::sync::LazyLock;

use fframes::{
    AnimateRuntimeInput, Frame, Shader, ShaderUniforms, Svgr, Transform,
    animation::{AnimationRuntime, Easing},
};

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;

pub const FONT_SANS: &str = "Inter";
pub const FONT_MONO: &str = "JetBrains Mono";

// Obsidian studio palette
pub const BG_DARK: &str = "#0B0F17";
pub const PANEL_BG: &str = "#0F1623";
pub const HEADER_BG: &str = "#141D2E";
pub const SUBBAR_BG: &str = "#101726";
pub const BORDER: &str = "#243047";
pub const BORDER_SOFT: &str = "#1C2638";
pub const INK: &str = "#F8FAFC";
pub const INK_SOFT: &str = "#E2E8F0";
pub const MUTED: &str = "#94A3B8";
pub const DIM: &str = "#64748B";

pub const BLUE: &str = "#286AFA";
pub const BLUE_BRIGHT: &str = "#60A5FA";
pub const BLUE_SOFT_BG: &str = "#132340";

pub const EMERALD: &str = "#059669";
pub const EMERALD_BRIGHT: &str = "#34D399";
pub const EMERALD_SOFT_BG: &str = "#0D2B21";

pub const CYAN_BRIGHT: &str = "#22D3EE";
pub const AMBER: &str = "#D97706";
pub const AMBER_BRIGHT: &str = "#F59E0B";
pub const AMBER_SOFT_BG: &str = "#2C1F0C";

// Cached AnimationRuntimes (never rebuilt per frame)
pub static SPRING_SNAPPY: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(
        2.0,
        &Easing::Spring {
            mass: 1.0,
            stiffness: 290.0,
            damping: 26.0,
        },
    )
});

pub static SPRING_SOFT: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(
        2.5,
        &Easing::Spring {
            mass: 1.0,
            stiffness: 185.0,
            damping: 22.0,
        },
    )
});

pub static EASE_OUT_FAST: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.28, &Easing::EaseOut));

pub static EASE_OUT_MED: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.48, &Easing::EaseOut));

pub static EASE_IN_FAST: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.26, &Easing::EaseIn));

pub static EASE_IN_OUT_PACKET: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.80, &Easing::EaseInOut));

pub static AURA_SHADER: LazyLock<Shader> =
    LazyLock::new(|| Shader::sksl(include_str!("shaders/aura.sksl")));

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn fade_in(frame: &Frame, at: f32) -> f32 {
    clamp01(frame.animate_runtime(AnimateRuntimeInput {
        on_second: at,
        from: 0.0,
        to: 1.0,
        animation_runtime: &EASE_OUT_FAST,
    }))
}

pub fn fade_out(frame: &Frame, at: f32) -> f32 {
    clamp01(frame.animate_runtime(AnimateRuntimeInput {
        on_second: at,
        from: 1.0,
        to: 0.0,
        animation_runtime: &EASE_IN_FAST,
    }))
}

pub fn spring_val(frame: &Frame, at: f32, from: f32, to: f32, snappy: bool) -> f32 {
    frame.animate_runtime(AnimateRuntimeInput {
        on_second: at,
        from,
        to,
        animation_runtime: if snappy {
            &SPRING_SNAPPY
        } else {
            &SPRING_SOFT
        },
    })
}

pub fn ease_val(frame: &Frame, at: f32, from: f32, to: f32, runtime: &AnimationRuntime) -> f32 {
    frame.animate_runtime(AnimateRuntimeInput {
        on_second: at,
        from,
        to,
        animation_runtime: runtime,
    })
}

/// Smooth cross-fade envelope for scenes using Overlap::Previous.
pub fn scene_fade(frame: &Frame, total_visible_sec: f32, fade_in_sec: f32, fade_out_sec: f32) -> f32 {
    let t = frame.seconds();
    let fi = if fade_in_sec > 0.0 {
        clamp01(t / fade_in_sec)
    } else {
        1.0
    };
    let fo = if fade_out_sec > 0.0 {
        clamp01((total_visible_sec - t) / fade_out_sec)
    } else {
        1.0
    };
    fi * fo
}

/// Smoothstep helper on [0, 1].
pub fn smoothstep(p: f32) -> f32 {
    let x = clamp01(p);
    x * x * (3.0 - 2.0 * x)
}

/// Typewriter prefix helper (safe on UTF-8 char boundaries).
pub fn typed_text(full: &str, t: f32, start: f32, duration: f32) -> String {
    if t <= start {
        return String::new();
    }
    let p = clamp01((t - start) / duration.max(0.01));
    let total = full.chars().count();
    let count = ((total as f32) * p).round() as usize;
    full.chars().take(count).collect()
}

/// GPU SkSL dark obsidian studio aura background.
pub fn aura_bg<'a>(frame: &Frame) -> Svgr<'a> {
    let pulse = ((frame.seconds() * 1.4).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let layer = AURA_SHADER.draw(frame, ShaderUniforms::new().float("uPulse", pulse));
    fframes::svgr!(
        <image href={layer.href()} x="0" y="0" width="1920" height="1080" />
    )
}

/// Subtle architectural grid overlay with unique pattern ID per scene.
pub fn subtle_grid<'a>(id: &'a str) -> Svgr<'a> {
    let fill_url = format!("url(#{id})");
    fframes::svgr!(
        <g opacity="0.26">
            <defs>
                <pattern id={id} width="48" height="48" patternUnits="userSpaceOnUse">
                    <path d="M 48 0 L 0 0 0 48" fill="none" stroke="#1E293B" stroke-width="1" />
                </pattern>
            </defs>
            <rect width="1920" height="1080" fill={fill_url} />
        </g>
    )
}

/// Clean geometric emblem for agent-bus: two agent nodes exchanging a live signal over a bus bar.
pub fn bus_emblem<'a>(cx: f32, cy: f32, size: f32, id_prefix: &'a str) -> Svgr<'a> {
    let scale = size / 120.0;
    let tf = format!("translate({cx:.1}, {cy:.1}) scale({scale:.4}) translate(-60, -60)");
    let g_bg = format!("{id_prefix}-bg");
    let g_bar = format!("{id_prefix}-bar");
    let u_bg = format!("url(#{g_bg})");
    let u_bar = format!("url(#{g_bar})");
    fframes::svgr!(
        <g transform={tf}>
            <defs>
                <linearGradient id={g_bg} x1="0" y1="0" x2="120" y2="120" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="#172338" />
                    <stop offset="100%" stop-color="#0E1522" />
                </linearGradient>
                <linearGradient id={g_bar} x1="26" y1="60" x2="94" y2="60" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="#60A5FA" />
                    <stop offset="50%" stop-color="#22D3EE" />
                    <stop offset="100%" stop-color="#34D399" />
                </linearGradient>
            </defs>
            <rect x="4" y="4" width="112" height="112" rx="28" fill={u_bg} stroke="#2B3D5B" stroke-width="2" />
            // Upper & lower signal rails
            <line x1="34" y1="48" x2="86" y2="48" stroke={u_bar.clone()} stroke-width="3.5" stroke-linecap="round" />
            <line x1="34" y1="72" x2="86" y2="72" stroke={u_bar} stroke-width="3.5" stroke-linecap="round" opacity="0.72" />
            // Direction chevrons
            <path d="M 76 41 L 86 48 L 76 55" fill="none" stroke="#34D399" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" />
            <path d="M 44 65 L 34 72 L 44 79" fill="none" stroke="#60A5FA" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" />
            // Endpoint agent nodes
            <circle cx="28" cy="48" r="6.5" fill="#60A5FA" />
            <circle cx="92" cy="72" r="6.5" fill="#34D399" />
        </g>
    )
}

/// Crisp vector lightning bolt (avoids missing emoji glyphs in embedded OTF/TTF fonts).
pub fn bolt_icon<'a>(x: f32, y: f32, color: &'a str) -> Svgr<'a> {
    let tf = format!("translate({x:.1}, {y:.1})");
    fframes::svgr!(
        <g transform={tf}>
            <path
                d="M 8 0 L 1 10 L 6.5 10 L 5 18 L 13 7.5 L 7.5 7.5 Z"
                fill={color}
            />
        </g>
    )
}

/// Crisp vector checkmark icon.
pub fn check_icon<'a>(x: f32, y: f32, color: &'a str) -> Svgr<'a> {
    let tf = format!("translate({x:.1}, {y:.1})");
    fframes::svgr!(
        <g transform={tf}>
            <path
                d="M 1 8.5 L 5.5 13 L 14.5 2.5"
                fill="none"
                stroke={color}
                stroke-width="2.6"
                stroke-linecap="round"
                stroke-linejoin="round"
            />
        </g>
    )
}

pub fn scale_about(cx: f32, cy: f32, s: f32) -> Transform {
    Transform {
        translate_x: (cx * (1.0 - s)) as f64,
        translate_y: (cy * (1.0 - s)) as f64,
        scale: fframes::Scale {
            x: s as f64,
            y: s as f64,
        },
        ..Default::default()
    }
}
