//! SkSL GPU shaders (Skia Vulkan) for the `agent-bus` 20s launch video:
//! - Act 2: Pure Obsidian (`#07090E`) dynamic spotlight pool tracking packet flight
//! - Act 3: Deep Highland Emerald (`#062E28`) parallax tailnet aurora gliding with 3D focus-rack
//! - Act 4: Accelerating converging hyperspace tension tunnel into 125ms vacuum breath
//! - Act 5: Pure Obsidian sub-drop impact + overhead volumetric spotlight + anamorphic flare sweep

/// Act 2: Pure Obsidian (`#07090E`) with studio overhead sheen and a luminous spotlight
/// that glides between Antigravity (left), the atomic inbox (center), and Claude Code (right).
pub const SHADER_LOCAL_SPOTLIGHT: &str = r#"
uniform float3 iResolution;
uniform float uTime;
uniform float uFocusX;
uniform float uWake;
uniform float uBeat;

half4 main(float2 coord) {
    float2 uv = coord / max(iResolution.xy, float2(1.0));
    float aspect = iResolution.x / max(iResolution.y, 1.0);

    // Pure Obsidian base (#07090E)
    float3 col = float3(0.027, 0.035, 0.055);

    // Subtle overhead studio cone
    float topGlow = exp(-pow((uv.y - 0.06) * 2.1, 2.0)) * exp(-pow((uv.x - 0.5) * 1.45, 2.0));
    col += float3(0.055, 0.095, 0.210) * topGlow * (0.58 + 0.14 * uBeat);

    // Dynamic moving spotlight tracking the live packet & active terminal
    float2 p = float2((uv.x - uFocusX) * aspect, uv.y - 0.53);
    float d = length(p);
    float spot = exp(-d * d * 3.2);
    float halo = exp(-d * d * 1.15);

    float3 cobalt = float3(0.118, 0.267, 0.847);  // #1E44D8
    float3 cyan = float3(0.220, 0.741, 0.973);    // #38BDF8
    float3 emerald = float3(0.204, 0.827, 0.600); // #34D399

    float3 activeCol = mix(mix(cobalt, cyan, 0.42), emerald, uWake);
    col += activeCol * spot * (0.24 + 0.18 * uWake + 0.06 * uBeat);
    col += activeCol * halo * (0.08 + 0.08 * uWake);

    // Subtle center atomic inbox pulse glow
    float2 cp = float2((uv.x - 0.5) * aspect, uv.y - 0.52);
    float cd = length(cp);
    float inboxGlow = exp(-cd * cd * 5.2) * (0.75 + 0.25 * sin(uTime * 3.4));
    col += mix(cyan, emerald, uWake) * inboxGlow * 0.16;

    // Crisp cinema vignette
    float vig = 1.0 - 0.36 * dot(uv - 0.5, uv - 0.5);
    col *= clamp(vig, 0.64, 1.0);

    return half4(half3(col), 1.0);
}
"#;

/// Act 3: Deep Highland Emerald (`#062E28`) with fluid parallax aurora ribbons
/// that physically shift with the 3D optical focus-rack camera across hosts.
pub const SHADER_TAILNET_AURORA: &str = r#"
uniform float3 iResolution;
uniform float uTime;
uniform float uCamPan;
uniform float3 uAccent;
uniform float uBeat;

half4 main(float2 coord) {
    float2 uv = coord / max(iResolution.xy, float2(1.0));
    float aspect = iResolution.x / max(iResolution.y, 1.0);

    // Deep Highland Emerald base (#062E28 -> rich edge falloff)
    float3 col = float3(0.024, 0.180, 0.157);

    // Parallax-shifted coordinate for fluid tailnet aurora ribbons
    float px = uv.x + uCamPan * 0.22;
    float yMid = uv.y - 0.54;

    float w1 = sin(px * 5.2 + uTime * 1.65) * 0.065 + cos(px * 9.8 - uTime * 1.15) * 0.028;
    float w2 = cos(px * 4.1 - uTime * 1.40 + 1.3) * 0.080 + sin(px * 8.2 + uTime * 1.90) * 0.024;
    float w3 = sin(px * 2.9 + uTime * 0.95 + 2.5) * 0.110;

    float r1 = exp(-pow((yMid - w1) * 9.5, 2.0));
    float r2 = exp(-pow((yMid - w2) * 7.2, 2.0));
    float r3 = exp(-pow((yMid - w3) * 4.4, 2.0));

    float3 mint = float3(0.204, 0.827, 0.600);
    float3 teal = float3(0.055, 0.520, 0.440);

    col += teal * r1 * (0.30 + 0.09 * uBeat);
    col += mix(mint, uAccent, 0.58) * r2 * (0.24 + 0.10 * uBeat);
    col += uAccent * r3 * 0.16;

    // Active centered hero host volumetric spotlight bloom
    float2 hp = float2((uv.x - 0.5) * aspect, uv.y - 0.56);
    float hd = length(hp);
    float aura = exp(-hd * hd * 2.5);
    float core = exp(-hd * hd * 7.5);
    col += uAccent * aura * (0.26 + 0.08 * uBeat);
    col += mix(uAccent, float3(0.92, 0.99, 0.97), 0.30) * core * 0.15;

    // Subtle studio floor horizon reflection
    float floorGlow = exp(-pow((uv.y - 0.86) * 7.5, 2.0)) * exp(-pow((uv.x - 0.5) * 1.5, 2.0));
    col += mix(mint, uAccent, 0.4) * floorGlow * 0.14;

    // Deep studio vignette
    float vig = 1.0 - 0.44 * dot(uv - 0.5, uv - 0.5);
    col *= clamp(vig, 0.54, 1.0);

    return half4(half3(col), 1.0);
}
"#;

/// Act 4 Riser (`16.1s .. 16.875s`): Accelerating converging hyperspace light-tunnel
/// building straight into the 125ms pure vacuum breath.
pub const SHADER_TENSION_TUNNEL: &str = r#"
uniform float3 iResolution;
uniform float uTime;
uniform float uCharge;

half4 main(float2 coord) {
    float2 uv = coord / max(iResolution.xy, float2(1.0));
    float aspect = iResolution.x / max(iResolution.y, 1.0);
    float2 p = float2((uv.x - 0.5) * aspect, uv.y - 0.48);
    float r = max(length(p), 0.002);
    float a = atan(p.y, p.x);

    // Deep obsidian void
    float3 col = float3(0.018, 0.025, 0.050);

    // Converging hyperspace speed-lines
    float speed = 7.0 + 20.0 * uCharge;
    float rays1 = pow(0.5 + 0.5 * sin(a * 18.0 + uTime * 2.8), 5.0);
    float rays2 = pow(0.5 + 0.5 * sin(a * 30.0 - uTime * 4.2 + 1.1), 7.0);
    float radialPulse = 0.5 + 0.5 * sin(1.7 / (r + 0.07) + uTime * speed);

    // Imploding concentric rings pulled into center singularity
    float rings = pow(0.5 + 0.5 * sin(r * 28.0 + uTime * (11.0 + 18.0 * uCharge)), 4.0);

    float3 cobalt = float3(0.118, 0.267, 0.847);
    float3 cyan = float3(0.220, 0.780, 0.990);
    float3 mint = float3(0.204, 0.827, 0.600);

    float tunnelMask = smoothstep(0.05, 0.72, r);
    col += cobalt * rays1 * radialPulse * tunnelMask * (0.48 + 0.58 * uCharge);
    col += cyan * rays2 * tunnelMask * (0.36 + 0.58 * uCharge);
    col += mix(cobalt, mint, 0.48) * rings * exp(-r * 1.4) * (0.30 + 0.50 * uCharge);

    // Growing central energy singularity
    float coreRadius = 5.4 - 2.5 * uCharge;
    float core = exp(-r * r * coreRadius * coreRadius);
    float flare = exp(-pow(p.y * 22.0, 2.0)) * exp(-abs(p.x) * (2.5 - 1.4 * uCharge));
    col += mix(cyan, float3(1.0, 1.0, 1.0), uCharge * 0.78) * core * (0.36 + 0.98 * uCharge);
    col += cyan * flare * (0.28 + 0.88 * uCharge);

    return half4(half3(col), 1.0);
}
"#;

/// Act 5 (`17.0s .. 20.0s`): Pure Obsidian (`#07090E`) Climax Finale Stage with explosive
/// sub-drop flash, overhead Cobalt/Cyan spotlight cone, and sweeping anamorphic lens flare.
pub const SHADER_FINALE_FLARE: &str = r#"
uniform float3 iResolution;
uniform float uTime;
uniform float uDropFlash;
uniform float uSweepX;
uniform float uBeat;

half4 main(float2 coord) {
    float2 uv = coord / max(iResolution.xy, float2(1.0));
    float aspect = iResolution.x / max(iResolution.y, 1.0);

    // Pure Obsidian (#07090E)
    float3 col = float3(0.027, 0.035, 0.055);

    // Overhead volumetric Cobalt/Cyan spotlight focusing on the emblem & wordmark
    float2 p = float2((uv.x - 0.5) * aspect, uv.y - 0.24);
    float d = length(p);
    float core = exp(-d * d * 3.0);
    float beam = exp(-pow((uv.x - 0.5) * (1.70 - uv.y * 0.58), 2.0)) * exp(-pow((uv.y - 0.28) * 1.35, 2.0));

    float breathe = 0.92 + 0.08 * sin(uTime * 2.6) + 0.06 * uBeat;
    float3 cobalt = float3(0.118, 0.267, 0.847);
    float3 cyan = float3(0.220, 0.741, 0.973);
    float3 mint = float3(0.204, 0.827, 0.600);

    col += cobalt * core * 0.44 * breathe;
    col += mix(cobalt, cyan, 0.45) * beam * 0.28 * breathe;

    // Explosive sub-drop impact flash & horizontal anamorphic streak at t = 0.0..0.55s
    float2 cp = float2((uv.x - 0.5) * aspect, uv.y - 0.44);
    float cd = length(cp);
    float dropCore = exp(-cd * cd * 2.2);
    float dropFlare = exp(-pow((uv.y - 0.44) * 24.0, 2.0)) * exp(-abs(uv.x - 0.5) * 1.3);
    col += mix(cyan, float3(1.0, 1.0, 1.0), 0.58) * dropCore * 0.72 * uDropFlash;
    col += float3(0.86, 0.96, 1.0) * dropFlare * 0.95 * uDropFlash;

    // Sweeping cinematic anamorphic lens flare across lockup & install command pill
    float sx = uv.x - uSweepX;
    float sweepCone = exp(-pow(sx * 4.2 + (uv.y - 0.36) * 1.05, 2.0));
    float sweepFlare = exp(-pow((uv.y - 0.38) * 30.0, 2.0)) * exp(-sx * sx * 7.5);
    float pillFlare = exp(-pow((uv.y - 0.56) * 26.0, 2.0)) * exp(-sx * sx * 6.5);
    col += cyan * sweepCone * 0.18;
    col += float3(0.84, 0.96, 1.0) * sweepFlare * 0.62;
    col += mix(cyan, mint, 0.45) * pillFlare * 0.42;

    // Subtle studio floor horizon glow under command pill
    float horizon = exp(-pow((uv.y - 0.57) * 8.0, 2.0)) * exp(-pow((uv.x - 0.5) * 1.4, 2.0));
    col += mix(cobalt, cyan, 0.38) * horizon * 0.20;

    return half4(half3(col), 1.0);
}
"#;
