//! Exact 120 BPM timing grid, scene boundaries, and spring/easing helpers
//! for the 20.0-second `agent-bus` Director's Cut launch video (1920x1080 @ 60 fps).

use std::sync::LazyLock;

use fframes::{
    AnimateRuntimeInput, Frame,
    animation::{AnimationRuntime, Easing},
};

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
pub const FPS: usize = 60;

/// 120 BPM musical grid: 0.50s per beat, 2.00s per bar.
pub const BPM_BEAT_S: f32 = 0.50;
pub const CLIMAX_ANCHOR_S: f32 = 17.00;
pub const VACUUM_START_GLOBAL_S: f32 = 16.875;

/// Exact scene durations (no overlaps -> frame-exact 20.000s / 1200 frames @ 60 fps).
pub const ACT1_DUR: f32 = 3.50; // 0.00 .. 3.50s
pub const ACT2_DUR: f32 = 5.00; // 3.50 .. 8.50s
pub const ACT3_DUR: f32 = 5.50; // 8.50 .. 14.00s
pub const ACT4_DUR: f32 = 3.00; // 14.00 .. 17.00s
pub const ACT5_DUR: f32 = 3.00; // 17.00 .. 20.00s
pub const TOTAL_DUR: f32 = ACT1_DUR + ACT2_DUR + ACT3_DUR + ACT4_DUR + ACT5_DUR;

/// Global start times of each Act.
pub const ACT1_START: f32 = 0.00;
pub const ACT2_START: f32 = 3.50;
pub const ACT3_START: f32 = 8.50;
pub const ACT4_START: f32 = 14.00;
pub const ACT5_START: f32 = 17.00;

/// Act 1 internal cues (global 0.00 .. 3.50s).
pub const A1_WORD2_AT: f32 = 0.50; // COPY-PASTING
pub const A1_WORD3_AT: f32 = 1.00; // BETWEEN AGENTS.
pub const A1_WHOOSH_AT: f32 = 1.60; // Pre-aperture air sweep
pub const A1_APERTURE_AT: f32 = 1.75; // Circular Cobalt aperture wipe + sub_drop

/// Act 2 internal cues (global 3.50 .. 8.50s; local 0.00 .. 5.00s).
pub const A2_PULLBACK_END: f32 = 1.15; // Macro zoom (1.45x, -1.6deg) -> full split stage
pub const A2_CMD_TYPE_START: f32 = 0.65;
pub const A2_CMD_TYPE_END: f32 = 1.40;
pub const A2_PKT1_START: f32 = 1.48; // Right -> Center 0001.json -> Left
pub const A2_PKT1_END: f32 = 2.22; // Left wakes in 16ms!
pub const A2_REPLY_TYPE_START: f32 = 2.75;
pub const A2_REPLY_TYPE_END: f32 = 3.45;
pub const A2_PKT2_START: f32 = 3.52; // Left -> Center 0002.json -> Right
pub const A2_PKT2_END: f32 = 4.26; // Right receives reply!

/// Act 3 internal cues (global 8.50 .. 14.00s; local 0.00 .. 5.50s).
pub const A3_WHIP_END: f32 = 0.16; // Horizontal whip-pan blur ends
pub const A3_RACK_HUB_AT: f32 = 1.75; // Focus-rack milan-ws -> shared-services
pub const A3_RACK_UNITY_AT: f32 = 3.55; // Focus-rack shared-services -> unity-dev4

/// Act 4 internal cues (global 14.00 .. 17.00s; local 0.00 .. 3.00s).
pub const A4_SLAM1_AT: f32 = 0.00; // 14.00s: ZERO DAEMON / by default (Porcelain)
pub const A4_SLAM2_AT: f32 = 0.70; // 14.70s: 0% IDLE CPU / inotify · long-poll (Cobalt)
pub const A4_SLAM3_AT: f32 = 1.40; // 15.40s: ONE CONFIG / across your tailnet (Emerald)
pub const A4_TUNNEL_AT: f32 = 2.10; // 16.10s: SkSL converging tension tunnel
pub const A4_VACUUM_AT: f32 = 2.875; // 16.875s .. 17.000s: 125ms pure vacuum breath

/// Act 5 internal cues (global 17.00 .. 20.00s; local 0.00 .. 3.00s).
pub const A5_CMD_START: f32 = 0.28;
pub const A5_CMD_LOCK: f32 = 1.18;

/// Cached FFrames snappy spring runtime for pill entrances & kinetic locks.
pub static SPRING_SNAPPY: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(
        1.6,
        &Easing::Spring {
            mass: 1.0,
            stiffness: 300.0,
            damping: 24.0,
        },
    )
});

#[inline]
pub fn spring_snappy(frame: &Frame, at: f32, from: f32, to: f32) -> f32 {
    frame.animate_runtime(AnimateRuntimeInput {
        on_second: at,
        from,
        to,
        animation_runtime: &SPRING_SNAPPY,
    })
}

#[inline]
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * clamp01(t)
}

#[inline]
pub fn lerp_unclamped(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn progress(t: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return if t >= start { 1.0 } else { 0.0 };
    }
    clamp01((t - start) / (end - start))
}

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = 1.0 - clamp01(t);
    1.0 - x * x * x
}

#[inline]
pub fn ease_in_cubic(t: f32) -> f32 {
    let x = clamp01(t);
    x * x * x
}

#[inline]
pub fn ease_out_expo(t: f32) -> f32 {
    let x = clamp01(t);
    if x >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * x)
    }
}

#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let x = clamp01(t);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// Crisp 120 BPM beat pulse (silent during 125ms vacuum breath and end tail).
#[inline]
pub fn beat_pulse(global_t: f32) -> f32 {
    if (VACUUM_START_GLOBAL_S..CLIMAX_ANCHOR_S).contains(&global_t) || global_t > 19.35 {
        return 0.0;
    }
    let anchor = if global_t >= CLIMAX_ANCHOR_S {
        CLIMAX_ANCHOR_S
    } else if global_t >= A1_APERTURE_AT {
        A1_APERTURE_AT
    } else {
        0.0
    };
    let phase = (global_t - anchor).rem_euclid(BPM_BEAT_S);
    (-phase * 7.5).exp()
}

/// Snappy damped spring (0 -> 1 with crisp subtle commercial overshoot).
#[inline]
pub fn spring_snap(t: f32, start: f32) -> f32 {
    let dt = (t - start).max(0.0);
    if dt <= 0.0 {
        return 0.0;
    }
    if dt >= 0.90 {
        return 1.0;
    }
    let omega = 17.5_f32;
    let zeta = 0.72_f32;
    let decay = (-zeta * omega * dt).exp();
    let wd = omega * (1.0 - zeta * zeta).sqrt();
    let val =
        1.0 - decay * ((wd * dt).cos() + (zeta / (1.0 - zeta * zeta).sqrt()) * (wd * dt).sin());
    val.clamp(0.0, 1.10)
}

/// Punchy spring for kinetic typography slams and emblem pops.
#[inline]
pub fn spring_pop(t: f32, start: f32) -> f32 {
    let dt = (t - start).max(0.0);
    if dt <= 0.0 {
        return 0.0;
    }
    if dt >= 1.05 {
        return 1.0;
    }
    let omega = 16.0_f32;
    let zeta = 0.62_f32;
    let decay = (-zeta * omega * dt).exp();
    let wd = omega * (1.0 - zeta * zeta).sqrt();
    let val =
        1.0 - decay * ((wd * dt).cos() + (zeta / (1.0 - zeta * zeta).sqrt()) * (wd * dt).sin());
    val.clamp(0.0, 1.15)
}

/// Safe UTF-8 typewriter slice helper.
pub fn typed_text(full: &str, t: f32, start: f32, end: f32) -> String {
    if t <= start {
        return String::new();
    }
    let p = progress(t, start, end);
    let total = full.chars().count();
    let count = ((total as f32) * p).round() as usize;
    full.chars().take(count).collect()
}
