//! Scenes for the agent-bus 11.2-second animated intro:
//! - Scene 1: `HookScene` (0.0s .. 2.4s) — Brand lockup + 4 supported agent pills
//! - Scene 2: `SplitDemoScene` (2.4s .. 8.8s, 0.35s overlap) — Live two-way file-backed demo
//! - Scene 3: `OutroScene` (8.8s .. 11.2s, 0.35s overlap) — 3 stat cards + one-liner install

use fframes::{Duration, FFramesContext, Frame, Overlap, Scene, Svgr, Transform};

use crate::theme::{
    AMBER, AMBER_BRIGHT, AMBER_SOFT_BG, BLUE, BLUE_BRIGHT, BLUE_SOFT_BG, BORDER, BORDER_SOFT,
    CYAN_BRIGHT, DIM, EMERALD, EMERALD_BRIGHT, EMERALD_SOFT_BG, FONT_MONO, FONT_SANS, HEADER_BG,
    INK, INK_SOFT, MUTED, PANEL_BG, SUBBAR_BG, aura_bg, bolt_icon, bus_emblem, check_icon, clamp01,
    fade_in, scale_about, scene_fade, smoothstep, spring_val, subtle_grid, typed_text,
};

// ===========================================================================
// SCENE 1 — HOOK / LOCKUP (0.0s .. 2.4s)
// ===========================================================================

#[derive(Debug)]
pub struct HookScene;

impl Scene for HookScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(2.4)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        // Visible immediately on frame 0; smooth cross-fade into Scene 2 over final 0.35s.
        let envelope = scene_fade(&frame, 2.4, 0.0, 0.35);

        let icon_scale = spring_val(&frame, 0.0, 0.88, 1.0, false).max(0.1);
        let icon_float = (t * 2.2).sin() * 2.5;

        let title_y = spring_val(&frame, 0.04, 18.0, 0.0, false);
        let sub_op = fade_in(&frame, 0.14);
        let sub_y = spring_val(&frame, 0.14, 18.0, 0.0, false);

        let pills: [(&str, f32, f32, &str, f32); 4] = [
            ("Claude Code", 466.0, 258.0, AMBER_BRIGHT, 0.24),
            ("Antigravity", 748.0, 246.0, BLUE_BRIGHT, 0.34),
            ("OpenCode", 1018.0, 232.0, CYAN_BRIGHT, 0.44),
            ("Codex", 1274.0, 180.0, EMERALD_BRIGHT, 0.54),
        ];

        let pill_nodes: Vec<Svgr<'a>> = pills
            .into_iter()
            .map(|(label, x, w, dot, at)| {
                let py = spring_val(&frame, at, 22.0, 0.0, true);
                let pop = fade_in(&frame, at);
                fframes::svgr!(
                    <g opacity={pop} transform={Transform::translate(x, 638.0 + py)}>
                        <rect x="0" y="0" width={w} height="64" rx="32" fill="#121A2A" stroke="#283752" stroke-width="1.6" />
                        <circle cx="30" cy="32" r="6.5" fill={dot} />
                        <text x="52" y="41" font-family={FONT_SANS} font-size="25" font-weight="600" fill={INK_SOFT}>
                            {label}
                        </text>
                    </g>
                )
            })
            .collect();

        let footer_op = fade_in(&frame, 0.72);
        let glow_r = 175.0 + (t * 2.4).sin() * 8.0;

        fframes::svgr!(
            <g opacity={envelope}>
                <defs>
                    <radialGradient id="s1-glow" cx="50%" cy="50%" r="50%">
                        <stop offset="0%" stop-color="#286AFA" stop-opacity="0.40" />
                        <stop offset="55%" stop-color="#059669" stop-opacity="0.14" />
                        <stop offset="100%" stop-color="#0B0F17" stop-opacity="0" />
                    </radialGradient>
                </defs>

                {aura_bg(&frame)}
                {subtle_grid("s1-grid")}

                // Studio glow behind emblem
                <circle cx="960" cy="278" r={glow_r} fill="url(#s1-glow)" />

                // Geometric agent-bus emblem
                <g transform={Transform::translate(0.0, icon_float)}>
                    <g transform={scale_about(960.0, 278.0, icon_scale)}>
                        {bus_emblem(960.0, 278.0, 114.0, "s1-emblem")}
                    </g>
                </g>

                // Main title lockup
                <g transform={Transform::translate(0.0, title_y)}>
                    <text
                        x="960"
                        y="468"
                        text-anchor="middle"
                        font-family={FONT_SANS}
                        font-size="112"
                        font-weight="800"
                        letter-spacing="-3.5"
                        fill={INK}
                    >
                        "agent-bus"
                    </text>
                </g>

                // Concise subtitle
                <g opacity={sub_op} transform={Transform::translate(0.0, sub_y)}>
                    <text
                        x="960"
                        y="550"
                        text-anchor="middle"
                        font-family={FONT_SANS}
                        font-size="38"
                        font-weight="500"
                        fill={MUTED}
                    >
                        "Zero-daemon local message bus for live CLI coding agents"
                    </text>
                </g>

                // 4 staggered agent pills
                {pill_nodes}

                // Micro architecture strip
                <text
                    x="960"
                    y="776"
                    text-anchor="middle"
                    font-family={FONT_MONO}
                    font-size="21"
                    font-weight="500"
                    fill={DIM}
                    opacity={footer_op}
                >
                    "~/.local/share/agent-bus  ·  inotify / FSEvents  ·  native Rust"
                </text>
            </g>
        )
    }
}

// ===========================================================================
// SCENE 2 — LIVE TWO-WAY SPLIT-SCREEN DEMO (2.4s .. 8.8s, 0.35s overlap)
// ===========================================================================

#[derive(Debug)]
pub struct SplitDemoScene;

impl Scene for SplitDemoScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(6.4)
    }

    fn overlap(&self) -> Overlap {
        Overlap::Previous(0.35)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        // Scene starts at global 2.05s (overlap) and ends at global 8.80s (length 6.75s).
        let g = 2.05 + t;
        let envelope = scene_fade(&frame, 6.75, 0.35, 0.35);

        let header_op = fade_in(&frame, 0.12);
        let header_y = spring_val(&frame, 0.12, 18.0, 0.0, true);
        let panels_y = spring_val(&frame, 0.18, 24.0, 0.0, true);
        let panels_op = fade_in(&frame, 0.16);

        // Subtle breathing dot for listening terminals
        let wait_pulse = 0.45 + 0.55 * ((g * 4.2).sin() * 0.5 + 0.5);

        // -------------------------------------------------------------------
        // RIGHT TERMINAL (Claude Code / claude-frontend) — sends #1, then waits, wakes on #2
        // -------------------------------------------------------------------
        let r_send_1 = "agent-bus send agy-backend \\";
        let r_send_2 = "\"Add currency to GET /v2/orders?\" \\";
        let r_send_3 = "--from claude-frontend";
        let r_send_all = format!("{r_send_1}\n{r_send_2}\n{r_send_3}");
        let r_typed = typed_text(&r_send_all, g, 2.60, 0.92);
        let mut r_lines = r_typed.split('\n');
        let r_l1 = r_lines.next().unwrap_or("").to_string();
        let r_l2 = r_lines.next().unwrap_or("").to_string();
        let r_l3 = r_lines.next().unwrap_or("").to_string();

        // Caret position while typing right send command (2.50s .. 3.58s)
        let r_caret_vis = g >= 2.50 && g < 3.58;
        let (r_cx, r_cy) = if r_typed.contains('\n') {
            if r_typed.matches('\n').count() >= 2 {
                (1134.0 + (r_l3.chars().count() as f32) * 12.1 + 2.0, 377.0)
            } else {
                (1134.0 + (r_l2.chars().count() as f32) * 12.1 + 2.0, 341.0)
            }
        } else {
            (1134.0 + (r_l1.chars().count() as f32) * 12.1 + 2.0, 305.0)
        };

        let r_sent_op = clamp01((g - 3.60) / 0.16);

        // Right terminal arms wait (4.55s .. 5.32s)
        let r_wait_cmd = typed_text("agent-bus wait claude-frontend --json", g, 4.55, 0.72);
        let r_wait_block_op = clamp01((g - 4.50) / 0.16);
        let r_wait_caret_vis = g >= 4.55 && g < 5.33;
        let r_wait_cx = 1134.0 + (r_wait_cmd.chars().count() as f32) * 12.0;
        let r_is_listening = g >= 5.35 && g < 7.40;
        let r_woken = g >= 7.40;
        let r_wait_status_op = if g >= 5.35 {
            if r_woken { 0.45 } else { clamp01((g - 5.35) / 0.16) }
        } else {
            0.0
        };

        // Right terminal wake border glow + received reply card (#2 at 7.40s)
        let r_wake_flash = if g >= 7.40 {
            let dt = g - 7.40;
            (0.28 + 0.72 * (-dt * 3.2).exp()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let r_reply_op = clamp01((g - 7.40) / 0.18);
        let r_reply_y = (1.0 - smoothstep((g - 7.40) / 0.26)) * 14.0;

        // -------------------------------------------------------------------
        // LEFT TERMINAL (Antigravity / agy-backend) — listening -> wakes on #1 -> replies #2
        // -------------------------------------------------------------------
        let l_woken = g >= 4.50;
        let l_wake_flash = if g >= 4.50 {
            let dt = g - 4.50;
            (0.26 + 0.74 * (-dt * 3.0).exp()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let l_wait1_op = if l_woken { 0.45 } else { 1.0 };

        let l_recv_op = clamp01((g - 4.50) / 0.18);
        let l_recv_y = (1.0 - smoothstep((g - 4.50) / 0.26)) * 14.0;

        // Left terminal types reply (5.15s .. 6.42s)
        let l_rep_1 = "agent-bus send claude-frontend \\";
        let l_rep_2 = "\"Added currency (ISO-4217)\" --reply-to 1";
        let l_rep_all = format!("{l_rep_1}\n{l_rep_2}");
        let l_typed = typed_text(&l_rep_all, g, 5.15, 1.22);
        let mut l_lines = l_typed.split('\n');
        let l_l1 = l_lines.next().unwrap_or("").to_string();
        let l_l2 = l_lines.next().unwrap_or("").to_string();
        let l_rep_block_op = clamp01((g - 5.08) / 0.16);
        let l_caret_vis = g >= 5.15 && g < 6.45;
        let (l_cx, l_cy) = if l_typed.contains('\n') {
            (118.0 + (l_l2.chars().count() as f32) * 12.1 + 2.0, 627.0)
        } else {
            (118.0 + (l_l1.chars().count() as f32) * 12.1 + 2.0, 591.0)
        };

        let l_sent_op = clamp01((g - 6.48) / 0.16);

        // Left terminal re-arms wait cleanly after sending reply (7.10s+)
        let l_rearm_op = clamp01((g - 7.10) / 0.22);

        // -------------------------------------------------------------------
        // CENTER BUS ANIMATED PACKETS
        // -------------------------------------------------------------------
        // Packet #1: Right -> Center -> Left (3.70s .. 4.50s) along y = 468
        let p1_active = g >= 3.70 && g <= 4.52;
        let p1_p = smoothstep((g - 3.70) / 0.80);
        let p1_x = 1074.0 - p1_p * 228.0; // 1074 -> 960 -> 846
        let p1_op = if p1_active {
            let fi = clamp01((g - 3.70) / 0.10);
            let fo = clamp01((4.52 - g) / 0.08);
            fi * fo
        } else {
            0.0
        };
        let p1_trail_w = (1080.0 - p1_x).clamp(1.0, 240.0);

        // Packet #2: Left -> Center -> Right (6.60s .. 7.40s) along y = 696
        let p2_active = g >= 6.60 && g <= 7.42;
        let p2_p = smoothstep((g - 6.60) / 0.80);
        let p2_x = 846.0 + p2_p * 228.0; // 846 -> 960 -> 1074
        let p2_op = if p2_active {
            let fi = clamp01((g - 6.60) / 0.10);
            let fo = clamp01((7.42 - g) / 0.08);
            fi * fo
        } else {
            0.0
        };
        let p2_trail_w = (p2_x - 840.0).clamp(1.0, 240.0);

        // Center hub flash states
        let hub_p1 = g >= 3.92 && g <= 4.46;
        let hub_p2 = g >= 6.82 && g <= 7.36;
        let (hub_bg, hub_stroke, hub_label_col, hub_top, hub_bot, hub_bot_col) = if hub_p1 {
            ("#102340", BLUE_BRIGHT, BLUE_BRIGHT, "WRITE ATOMIC", "0001.json", "#E0F2FE")
        } else if hub_p2 {
            ("#0D2B21", EMERALD_BRIGHT, EMERALD_BRIGHT, "WRITE ATOMIC", "0002.json", "#D1FAE5")
        } else {
            ("#101726", BORDER, DIM, "ATOMIC INBOX", "inotify", MUTED)
        };

        // Left & Right terminal border strokes
        let l_border = if l_woken { EMERALD_BRIGHT } else { BORDER };
        let r_border = if r_woken { EMERALD_BRIGHT } else { BORDER };

        fframes::svgr!(
            <g opacity={envelope}>
                {aura_bg(&frame)}
                {subtle_grid("s2-grid")}

                // Top centered header caption
                <g opacity={header_op} transform={Transform::translate(0.0, header_y)}>
                    <text
                        x="960"
                        y="64"
                        text-anchor="middle"
                        font-family={FONT_MONO}
                        font-size="16"
                        font-weight="600"
                        letter-spacing="2.2"
                        fill={BLUE_BRIGHT}
                    >
                        "LIVE TWO-WAY SESSION DEMO"
                    </text>
                    <text
                        x="960"
                        y="124"
                        text-anchor="middle"
                        font-family={FONT_SANS}
                        font-size="44"
                        font-weight="700"
                        letter-spacing="-1.2"
                        fill={INK}
                    >
                        "Instant file-backed wakeups — zero daemon, zero polling"
                    </text>
                </g>

                // Main split-screen workspace
                <g opacity={panels_op} transform={Transform::translate(0.0, panels_y)}>
                    // =======================================================
                    // LEFT TERMINAL: Antigravity (agy-backend)
                    // =======================================================
                    // Subtle emerald outer glow when woken
                    {if l_wake_flash > 0.01 {
                        Some(fframes::svgr!(
                            <rect
                                x="58"
                                y="178"
                                width="788"
                                height="828"
                                rx="22"
                                fill="none"
                                stroke={EMERALD_BRIGHT}
                                stroke-width="5"
                                opacity={l_wake_flash * 0.42}
                            />
                        ))
                    } else {
                        None
                    }}

                    // Window shadow + shell
                    <rect x="70" y="196" width="776" height="816" rx="18" fill="#04070D" opacity="0.55" />
                    <rect x="64" y="184" width="776" height="816" rx="18" fill={PANEL_BG} stroke={l_border} stroke-width="1.8" />

                    // Window header chrome
                    <path d="M 82 184 L 822 184 Q 840 184 840 202 L 840 242 L 64 242 L 64 202 Q 64 184 82 184 Z" fill={HEADER_BG} />
                    <line x1="64" y1="242" x2="840" y2="242" stroke={BORDER_SOFT} stroke-width="1.2" />

                    // Window dots
                    <circle cx="92" cy="213" r="6" fill="#EF4444" />
                    <circle cx="114" cy="213" r="6" fill="#F59E0B" />
                    <circle cx="136" cy="213" r="6" fill="#22C55E" />

                    // Agent badge
                    <rect x="158" y="197" width="114" height="32" rx="16" fill={BLUE_SOFT_BG} stroke={BLUE} stroke-width="1.2" />
                    <text x="215" y="218" text-anchor="middle" font-family={FONT_SANS} font-size="15" font-weight="600" fill={BLUE_BRIGHT}>
                        "Antigravity"
                    </text>

                    // Peer name + session title
                    <text x="286" y="219" font-family={FONT_MONO} font-size="17" font-weight="700" fill={INK}>
                        "agy-backend"
                    </text>
                    <text x="410" y="219" font-family={FONT_SANS} font-size="16" font-weight="500" fill={MUTED}>
                        "· \"API Schema Work\""
                    </text>

                    // Left status pill (listening -> woke in 16ms)
                    {if l_woken {
                        Some(fframes::svgr!(
                            <g>
                                <rect x="640" y="196" width="180" height="34" rx="17" fill="#103829" stroke={EMERALD_BRIGHT} stroke-width="1.4" />
                                {bolt_icon(655.0, 204.0, EMERALD_BRIGHT)}
                                <text x="676" y="219" font-family={FONT_SANS} font-size="16" font-weight="700" fill="#A7F3D0">
                                    "woke in 16ms"
                                </text>
                            </g>
                        ))
                    } else {
                        Some(fframes::svgr!(
                            <g>
                                <rect x="640" y="196" width="180" height="34" rx="17" fill={EMERALD_SOFT_BG} stroke={EMERALD} stroke-width="1.3" />
                                <circle cx="670" cy="213" r="5" fill={EMERALD_BRIGHT} opacity={wait_pulse} />
                                <text x="686" y="219" font-family={FONT_SANS} font-size="16" font-weight="600" fill={EMERALD_BRIGHT}>
                                    "listening"
                                </text>
                            </g>
                        ))
                    }}

                    // Sub-header strip
                    <rect x="65" y="243" width="774" height="39" fill={SUBBAR_BG} />
                    <line x1="64" y1="282" x2="840" y2="282" stroke={BORDER_SOFT} stroke-width="1.2" />
                    <text x="92" y="268" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        "~/dev/backend"
                    </text>
                    <text x="812" y="268" text-anchor="end" font-family={FONT_MONO} font-size="15" font-weight="600" fill={EMERALD_BRIGHT}>
                        {if l_woken && l_rearm_op < 0.5 {
                            "woken via inotify · 16ms"
                        } else {
                            "0% CPU · inotify"
                        }}
                    </text>

                    // Left Block 1: Initial wait command (always visible)
                    <text x="92" y="326" font-family={FONT_MONO} font-size="20" font-weight="700" fill={BLUE_BRIGHT}>"$"</text>
                    <text x="118" y="326" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                        "agent-bus wait agy-backend --json"
                    </text>
                    <g opacity={l_wait1_op}>
                        <circle cx="99" cy="356" r="4.5" fill={EMERALD_BRIGHT} opacity={if l_woken { 0.5 } else { wait_pulse }} />
                        <text x="114" y="362" font-family={FONT_MONO} font-size="17" font-weight="400" fill={DIM}>
                            "waiting on ~/.local/share/agent-bus/inbox/agy-backend ..."
                        </text>
                    </g>

                    // Left Block 2: Received message #1 card (appears at 4.50s)
                    {if l_recv_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={l_recv_op} transform={Transform::translate(0.0, l_recv_y)}>
                                <rect x="92" y="396" width="720" height="166" rx="12" fill="#0C1C23" stroke={EMERALD} stroke-width="1.5" />
                                <rect x="92" y="410" width="4.5" height="138" rx="2.2" fill={EMERALD_BRIGHT} />

                                <rect x="114" y="412" width="136" height="28" rx="14" fill={EMERALD_SOFT_BG} stroke={EMERALD} stroke-width="1" />
                                <text x="182" y="431" text-anchor="middle" font-family={FONT_MONO} font-size="14" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "RECEIVED #1"
                                </text>
                                <text x="264" y="431" font-family={FONT_SANS} font-size="16" font-weight="600" fill={INK_SOFT}>
                                    "from claude-frontend"
                                </text>
                                <text x="792" y="431" text-anchor="end" font-family={FONT_MONO} font-size="14" font-weight="600" fill={EMERALD_BRIGHT}>
                                    "16ms"
                                </text>

                                <text x="114" y="476" font-family={FONT_MONO} font-size="18.5" font-weight="500" fill="#CBD5E1">
                                    "{ \"id\": 1, \"from\": \"claude-frontend\","
                                </text>
                                <text x="114" y="508" font-family={FONT_MONO} font-size="18.5" font-weight="600" fill={INK}>
                                    "  \"body\": \"Add currency to GET /v2/orders?\" }"
                                </text>
                                <text x="114" y="542" font-family={FONT_MONO} font-size="15.5" font-weight="500" fill={DIM}>
                                    "cursor → 1  ·  exit 0  ·  agent woke reactively"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Left Block 3: Typing reply command (5.15s .. 6.42s)
                    {if l_rep_block_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={l_rep_block_op}>
                                <text x="92" y="612" font-family={FONT_MONO} font-size="20" font-weight="700" fill={BLUE_BRIGHT}>"$"</text>
                                <text x="118" y="612" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                                    {l_l1}
                                </text>
                                <text x="118" y="648" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                                    {l_l2}
                                </text>
                                {if l_caret_vis {
                                    Some(fframes::svgr!(
                                        <rect x={l_cx} y={l_cy} width="10" height="24" rx="2" fill={BLUE_BRIGHT} opacity="0.92" />
                                    ))
                                } else {
                                    None
                                }}
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Left Block 4: Sent #2 confirmation (6.48s+)
                    {if l_sent_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={l_sent_op}>
                                {check_icon(92.0, 686.0, EMERALD_BRIGHT)}
                                <text x="118" y="700" font-family={FONT_MONO} font-size="19" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "sent #2"
                                </text>
                                <text x="218" y="700" font-family={FONT_MONO} font-size="19" font-weight="500" fill={MUTED}>
                                    "recipient_listening:"
                                </text>
                                <text x="454" y="700" font-family={FONT_MONO} font-size="19" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "true"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Left Block 5: Re-armed wait (7.10s+)
                    {if l_rearm_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={l_rearm_op}>
                                <text x="92" y="760" font-family={FONT_MONO} font-size="19" font-weight="700" fill={BLUE_BRIGHT}>"$"</text>
                                <text x="118" y="760" font-family={FONT_MONO} font-size="19" font-weight="500" fill={INK_SOFT}>
                                    "agent-bus wait agy-backend --since 1 --json"
                                </text>
                                <circle cx="99" cy="790" r="4.5" fill={EMERALD_BRIGHT} opacity={wait_pulse} />
                                <text x="114" y="796" font-family={FONT_MONO} font-size="16.5" font-weight="400" fill={DIM}>
                                    "waiting on ~/.local/share/agent-bus/inbox/agy-backend ..."
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Left terminal footer
                    <line x1="64" y1="950" x2="840" y2="950" stroke={BORDER_SOFT} stroke-width="1.2" />
                    <text x="92" y="980" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        "peer: agy-backend"
                    </text>
                    <text x="812" y="980" text-anchor="end" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        {if l_woken { "cursor: 1" } else { "cursor: 0" }}
                    </text>

                    // =======================================================
                    // CENTER BUS COLUMN (x = 840 .. 1080, cx = 960)
                    // =======================================================
                    // Vertical bus spine
                    <line
                        x1="960"
                        y1="312"
                        x2="960"
                        y2="896"
                        stroke="#25344E"
                        stroke-width="2"
                        stroke-dasharray="5 7"
                    />

                    // Top directory pill
                    <rect x="848" y="250" width="224" height="58" rx="14" fill="#111929" stroke="#283854" stroke-width="1.4" />
                    <text x="960" y="273" text-anchor="middle" font-family={FONT_MONO} font-size="12.5" font-weight="700" letter-spacing="1.2" fill={BLUE_BRIGHT}>
                        "FILE-BACKED BUS"
                    </text>
                    <text x="960" y="295" text-anchor="middle" font-family={FONT_MONO} font-size="13.5" font-weight="500" fill={MUTED}>
                        "~/.local/share/agent-bus"
                    </text>

                    // Upper lane guide (Right -> Left at y = 468)
                    <line x1="840" y1="468" x2="1080" y2="468" stroke="#223047" stroke-width="2" stroke-dasharray="5 6" />
                    <polygon points="844,468 855,462 855,474" fill="#334563" />

                    // Lower lane guide (Left -> Right at y = 696)
                    <line x1="840" y1="696" x2="1080" y2="696" stroke="#223047" stroke-width="2" stroke-dasharray="5 6" />
                    <polygon points="1076,696 1065,690 1065,702" fill="#334563" />

                    // Center atomic hub node
                    <rect x="864" y="548" width="192" height="68" rx="16" fill={hub_bg} stroke={hub_stroke} stroke-width="1.6" />
                    <text x="960" y="575" text-anchor="middle" font-family={FONT_MONO} font-size="12.5" font-weight="700" letter-spacing="1.1" fill={hub_label_col}>
                        {hub_top}
                    </text>
                    <text x="960" y="599" text-anchor="middle" font-family={FONT_MONO} font-size="16" font-weight="600" fill={hub_bot_col}>
                        {hub_bot}
                    </text>

                    // Bottom zero-daemon badge
                    <rect x="862" y="898" width="196" height="40" rx="20" fill="#0E1523" stroke={BORDER} stroke-width="1.3" />
                    <text x="960" y="923" text-anchor="middle" font-family={FONT_MONO} font-size="13.5" font-weight="500" fill={DIM}>
                        "0 daemons · 0 ports"
                    </text>

                    // =======================================================
                    // RIGHT TERMINAL: Claude Code (claude-frontend)
                    // =======================================================
                    // Subtle emerald outer glow when reply arrives
                    {if r_wake_flash > 0.01 {
                        Some(fframes::svgr!(
                            <rect
                                x="1074"
                                y="178"
                                width="788"
                                height="828"
                                rx="22"
                                fill="none"
                                stroke={EMERALD_BRIGHT}
                                stroke-width="5"
                                opacity={r_wake_flash * 0.42}
                            />
                        ))
                    } else {
                        None
                    }}

                    // Window shadow + shell
                    <rect x="1086" y="196" width="776" height="816" rx="18" fill="#04070D" opacity="0.55" />
                    <rect x="1080" y="184" width="776" height="816" rx="18" fill={PANEL_BG} stroke={r_border} stroke-width="1.8" />

                    // Window header chrome
                    <path d="M 1098 184 L 1838 184 Q 1856 184 1856 202 L 1856 242 L 1080 242 L 1080 202 Q 1080 184 1098 184 Z" fill={HEADER_BG} />
                    <line x1="1080" y1="242" x2="1856" y2="242" stroke={BORDER_SOFT} stroke-width="1.2" />

                    // Window dots
                    <circle cx="1108" cy="213" r="6" fill="#EF4444" />
                    <circle cx="1130" cy="213" r="6" fill="#F59E0B" />
                    <circle cx="1152" cy="213" r="6" fill="#22C55E" />

                    // Agent badge
                    <rect x="1174" y="197" width="118" height="32" rx="16" fill={AMBER_SOFT_BG} stroke={AMBER} stroke-width="1.2" />
                    <text x="1233" y="218" text-anchor="middle" font-family={FONT_SANS} font-size="15" font-weight="600" fill={AMBER_BRIGHT}>
                        "Claude Code"
                    </text>

                    // Peer name + session title
                    <text x="1306" y="219" font-family={FONT_MONO} font-size="17" font-weight="700" fill={INK}>
                        "claude-frontend"
                    </text>
                    <text x="1468" y="219" font-family={FONT_SANS} font-size="16" font-weight="500" fill={MUTED}>
                        "· \"Checkout UI\""
                    </text>

                    // Right status pill (active -> listening -> woke in 16ms)
                    {if r_woken {
                        Some(fframes::svgr!(
                            <g>
                                <rect x="1656" y="196" width="180" height="34" rx="17" fill="#103829" stroke={EMERALD_BRIGHT} stroke-width="1.4" />
                                {bolt_icon(1671.0, 204.0, EMERALD_BRIGHT)}
                                <text x="1692" y="219" font-family={FONT_SANS} font-size="16" font-weight="700" fill="#A7F3D0">
                                    "woke in 16ms"
                                </text>
                            </g>
                        ))
                    } else if r_is_listening {
                        Some(fframes::svgr!(
                            <g>
                                <rect x="1656" y="196" width="180" height="34" rx="17" fill={EMERALD_SOFT_BG} stroke={EMERALD} stroke-width="1.3" />
                                <circle cx="1686" cy="213" r="5" fill={EMERALD_BRIGHT} opacity={wait_pulse} />
                                <text x="1702" y="219" font-family={FONT_SANS} font-size="16" font-weight="600" fill={EMERALD_BRIGHT}>
                                    "listening"
                                </text>
                            </g>
                        ))
                    } else {
                        Some(fframes::svgr!(
                            <g>
                                <rect x="1676" y="196" width="160" height="34" rx="17" fill={BLUE_SOFT_BG} stroke={BLUE} stroke-width="1.3" />
                                <circle cx="1708" cy="213" r="5" fill={BLUE_BRIGHT} />
                                <text x="1724" y="219" font-family={FONT_SANS} font-size="16" font-weight="600" fill={BLUE_BRIGHT}>
                                    "active"
                                </text>
                            </g>
                        ))
                    }}

                    // Sub-header strip
                    <rect x="1081" y="243" width="774" height="39" fill={SUBBAR_BG} />
                    <line x1="1080" y1="282" x2="1856" y2="282" stroke={BORDER_SOFT} stroke-width="1.2" />
                    <text x="1108" y="268" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        "~/dev/frontend"
                    </text>
                    <text
                        x="1828"
                        y="268"
                        text-anchor="end"
                        font-family={FONT_MONO}
                        font-size="15"
                        font-weight="600"
                        fill={if r_woken || r_is_listening { EMERALD_BRIGHT } else { BLUE_BRIGHT }}
                    >
                        {if r_woken {
                            "woken via inotify · 16ms"
                        } else if r_is_listening {
                            "0% CPU · inotify"
                        } else {
                            "sending message"
                        }}
                    </text>

                    // Right Block 1: Typed send command (2.60s .. 3.55s)
                    <text x="1108" y="326" font-family={FONT_MONO} font-size="20" font-weight="700" fill={AMBER_BRIGHT}>"$"</text>
                    <text x="1134" y="326" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                        {r_l1}
                    </text>
                    <text x="1134" y="362" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                        {r_l2}
                    </text>
                    <text x="1134" y="398" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                        {r_l3}
                    </text>
                    {if r_caret_vis {
                        Some(fframes::svgr!(
                            <rect x={r_cx} y={r_cy} width="10" height="24" rx="2" fill={AMBER_BRIGHT} opacity="0.92" />
                        ))
                    } else {
                        None
                    }}

                    // Right Block 2: Sent #1 output (3.60s+)
                    {if r_sent_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={r_sent_op}>
                                {check_icon(1108.0, 438.0, EMERALD_BRIGHT)}
                                <text x="1134" y="452" font-family={FONT_MONO} font-size="19" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "sent #1"
                                </text>
                                <text x="1234" y="452" font-family={FONT_MONO} font-size="19" font-weight="500" fill={MUTED}>
                                    "recipient_listening:"
                                </text>
                                <text x="1470" y="452" font-family={FONT_MONO} font-size="19" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "true"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Right Block 3: Arms wait (4.55s .. 5.35s)
                    {if r_wait_block_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={r_wait_block_op}>
                                <text x="1108" y="516" font-family={FONT_MONO} font-size="20" font-weight="700" fill={AMBER_BRIGHT}>"$"</text>
                                <text x="1134" y="516" font-family={FONT_MONO} font-size="20" font-weight="500" fill={INK}>
                                    {r_wait_cmd}
                                </text>
                                {if r_wait_caret_vis {
                                    Some(fframes::svgr!(
                                        <rect x={r_wait_cx} y="495" width="10" height="24" rx="2" fill={AMBER_BRIGHT} opacity="0.92" />
                                    ))
                                } else {
                                    None
                                }}
                            </g>
                        ))
                    } else {
                        None
                    }}

                    {if r_wait_status_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={r_wait_status_op}>
                                <circle cx="1115" cy="546" r="4.5" fill={EMERALD_BRIGHT} opacity={if r_woken { 0.5 } else { wait_pulse }} />
                                <text x="1130" y="552" font-family={FONT_MONO} font-size="17" font-weight="400" fill={DIM}>
                                    "waiting on ~/.local/share/agent-bus/inbox/claude-frontend ..."
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Right Block 4: Received Reply #2 card (7.40s+)
                    {if r_reply_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={r_reply_op} transform={Transform::translate(0.0, r_reply_y)}>
                                <rect x="1108" y="590" width="720" height="172" rx="12" fill="#0C1C23" stroke={EMERALD_BRIGHT} stroke-width="1.6" />
                                <rect x="1108" y="604" width="4.5" height="144" rx="2.2" fill={EMERALD_BRIGHT} />

                                <rect x="1130" y="606" width="114" height="28" rx="14" fill={EMERALD_SOFT_BG} stroke={EMERALD_BRIGHT} stroke-width="1" />
                                <text x="1187" y="625" text-anchor="middle" font-family={FONT_MONO} font-size="14" font-weight="700" fill={EMERALD_BRIGHT}>
                                    "REPLY #2"
                                </text>
                                <text x="1258" y="625" font-family={FONT_SANS} font-size="16" font-weight="600" fill={INK_SOFT}>
                                    "from agy-backend · reply_to #1"
                                </text>
                                <text x="1808" y="625" text-anchor="end" font-family={FONT_MONO} font-size="14" font-weight="600" fill={EMERALD_BRIGHT}>
                                    "16ms"
                                </text>

                                <text x="1130" y="668" font-family={FONT_MONO} font-size="18.5" font-weight="500" fill="#CBD5E1">
                                    "{ \"id\": 2, \"reply_to\": 1, \"from\": \"agy-backend\","
                                </text>
                                <text x="1130" y="700" font-family={FONT_MONO} font-size="18.5" font-weight="600" fill={INK}>
                                    "  \"body\": \"Added currency (ISO-4217)\" }"
                                </text>
                                <text x="1130" y="736" font-family={FONT_MONO} font-size="15.5" font-weight="600" fill={EMERALD_BRIGHT}>
                                    "cursor → 2  ·  exit 0  ·  round-trip complete"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Right terminal footer
                    <line x1="1080" y1="950" x2="1856" y2="950" stroke={BORDER_SOFT} stroke-width="1.2" />
                    <text x="1108" y="980" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        "peer: claude-frontend"
                    </text>
                    <text x="1828" y="980" text-anchor="end" font-family={FONT_MONO} font-size="15" font-weight="500" fill={DIM}>
                        {if r_woken { "cursor: 2" } else { "cursor: 0" }}
                    </text>

                    // =======================================================
                    // FLYING MESSAGE PACKETS (rendered on top of bus & edges)
                    // =======================================================
                    // Packet #1: Right -> Center -> Left (3.70s .. 4.50s)
                    {if p1_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={p1_op}>
                                // Lit conduit trail
                                <rect x={p1_x} y="465" width={p1_trail_w} height="6" rx="3" fill={BLUE_BRIGHT} opacity="0.45" />
                                <rect x={p1_x} y="466.5" width={p1_trail_w} height="3" rx="1.5" fill="#93C5FD" />
                                // Soft outer glow pill
                                <rect x={p1_x - 82.0} y="440" width="164" height="56" rx="28" fill={BLUE_BRIGHT} opacity="0.22" />
                                // Crisp packet pill
                                <rect x={p1_x - 74.0} y="446" width="148" height="44" rx="22" fill="#0F264A" stroke={BLUE_BRIGHT} stroke-width="2" />
                                <text
                                    x={p1_x}
                                    y="474"
                                    text-anchor="middle"
                                    font-family={FONT_MONO}
                                    font-size="17"
                                    font-weight="700"
                                    fill="#E0F2FE"
                                >
                                    "← 0001.json"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}

                    // Packet #2: Left -> Center -> Right (6.60s .. 7.40s)
                    {if p2_op > 0.01 {
                        Some(fframes::svgr!(
                            <g opacity={p2_op}>
                                // Lit conduit trail
                                <rect x="840" y="693" width={p2_trail_w} height="6" rx="3" fill={EMERALD_BRIGHT} opacity="0.45" />
                                <rect x="840" y="694.5" width={p2_trail_w} height="3" rx="1.5" fill="#A7F3D0" />
                                // Soft outer glow pill
                                <rect x={p2_x - 82.0} y="668" width="164" height="56" rx="28" fill={EMERALD_BRIGHT} opacity="0.22" />
                                // Crisp packet pill
                                <rect x={p2_x - 74.0} y="674" width="148" height="44" rx="22" fill="#0D2E22" stroke={EMERALD_BRIGHT} stroke-width="2" />
                                <text
                                    x={p2_x}
                                    y="702"
                                    text-anchor="middle"
                                    font-family={FONT_MONO}
                                    font-size="17"
                                    font-weight="700"
                                    fill="#D1FAE5"
                                >
                                    "0002.json →"
                                </text>
                            </g>
                        ))
                    } else {
                        None
                    }}
                </g>
            </g>
        )
    }
}

// ===========================================================================
// SCENE 3 — CLEAN OUTRO / ONE-LINER INSTALL (8.8s .. 11.2s, 0.35s overlap)
// ===========================================================================

#[derive(Debug)]
pub struct OutroScene;

impl Scene for OutroScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(2.4)
    }

    fn overlap(&self) -> Overlap {
        Overlap::Previous(0.35)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        // Smooth fade in during overlap, holds crisp at full opacity to the end.
        let envelope = scene_fade(&frame, 2.75, 0.35, 0.0);

        let icon_scale = spring_val(&frame, 0.10, 0.85, 1.0, false).max(0.1);
        let title_op = fade_in(&frame, 0.14);
        let title_y = spring_val(&frame, 0.14, 18.0, 0.0, false);

        let cards: [(&str, &str, f32, &str, f32); 3] = [
            ("0% idle CPU", "inotify / FSEvents", 230.0, EMERALD_BRIGHT, 0.24),
            ("~3.5 MB RSS", "native Rust binary", 730.0, BLUE_BRIGHT, 0.34),
            ("Zero daemon", "atomic file inbox", 1230.0, CYAN_BRIGHT, 0.44),
        ];

        let card_nodes: Vec<Svgr<'a>> = cards
            .into_iter()
            .map(|(stat, sub, x, accent, at)| {
                let cy = spring_val(&frame, at, 22.0, 0.0, true);
                let cop = fade_in(&frame, at);
                fframes::svgr!(
                    <g opacity={cop} transform={Transform::translate(x, 442.0 + cy)}>
                        <rect x="4" y="10" width="460" height="196" rx="18" fill="#04070D" opacity="0.45" />
                        <rect x="0" y="0" width="460" height="196" rx="18" fill="#111928" stroke={BORDER} stroke-width="1.6" />
                        <rect x="180" y="0" width="100" height="4.5" rx="2.2" fill={accent} />
                        <text
                            x="230"
                            y="92"
                            text-anchor="middle"
                            font-family={FONT_SANS}
                            font-size="48"
                            font-weight="800"
                            letter-spacing="-1.2"
                            fill={INK}
                        >
                            {stat}
                        </text>
                        <text
                            x="230"
                            y="144"
                            text-anchor="middle"
                            font-family={FONT_MONO}
                            font-size="22"
                            font-weight="500"
                            fill={accent}
                        >
                            {sub}
                        </text>
                    </g>
                )
            })
            .collect();

        let cmd_op = fade_in(&frame, 0.56);
        let cmd_y = spring_val(&frame, 0.56, 20.0, 0.0, true);
        let foot_op = fade_in(&frame, 0.72);
        let glow_r = 160.0 + (t * 2.0).sin() * 6.0;

        fframes::svgr!(
            <g opacity={envelope}>
                <defs>
                    <radialGradient id="s3-glow" cx="50%" cy="50%" r="50%">
                        <stop offset="0%" stop-color="#286AFA" stop-opacity="0.34" />
                        <stop offset="55%" stop-color="#059669" stop-opacity="0.14" />
                        <stop offset="100%" stop-color="#0B0F17" stop-opacity="0" />
                    </radialGradient>
                </defs>

                {aura_bg(&frame)}
                {subtle_grid("s3-grid")}

                // Studio glow behind emblem
                <circle cx="960" cy="180" r={glow_r} fill="url(#s3-glow)" />

                // Emblem + Title
                <g transform={scale_about(960.0, 180.0, icon_scale)}>
                    {bus_emblem(960.0, 180.0, 86.0, "s3-emblem")}
                </g>

                <g opacity={title_op} transform={Transform::translate(0.0, title_y)}>
                    <text
                        x="960"
                        y="314"
                        text-anchor="middle"
                        font-family={FONT_SANS}
                        font-size="92"
                        font-weight="800"
                        letter-spacing="-3"
                        fill={INK}
                    >
                        "agent-bus"
                    </text>
                    <text
                        x="960"
                        y="374"
                        text-anchor="middle"
                        font-family={FONT_SANS}
                        font-size="30"
                        font-weight="500"
                        fill={MUTED}
                    >
                        "Zero-daemon local message bus for live CLI coding agents"
                    </text>
                </g>

                // 3 Crisp Stat Cards
                {card_nodes}

                // One-liner install command box
                <g opacity={cmd_op} transform={Transform::translate(0.0, cmd_y)}>
                    <text
                        x="960"
                        y="700"
                        text-anchor="middle"
                        font-family={FONT_MONO}
                        font-size="16"
                        font-weight="600"
                        letter-spacing="2"
                        fill={BLUE_BRIGHT}
                    >
                        "INSTALL IN ONE LINE"
                    </text>
                    <rect x="234" y="728" width="1460" height="112" rx="18" fill="#04070D" opacity="0.50" />
                    <rect x="230" y="720" width="1460" height="112" rx="18" fill="#0D1524" stroke="#2C3E5E" stroke-width="1.8" />
                    <text x="326" y="786" font-family={FONT_MONO} font-size="24" font-weight="700" fill={EMERALD_BRIGHT}>
                        "$"
                    </text>
                    <text x="354" y="786" font-family={FONT_MONO} font-size="24" font-weight="500" fill={INK}>
                        "curl -fsSL https://raw.githubusercontent.com/milansimek/agent-bus/main/install.sh | sh"
                    </text>
                </g>

                // Clean footer metadata
                <text
                    x="960"
                    y="906"
                    text-anchor="middle"
                    font-family={FONT_SANS}
                    font-size="22"
                    font-weight="500"
                    fill={DIM}
                    opacity={foot_op}
                >
                    "github.com/milansimek/agent-bus  ·  MIT License  ·  Linux · macOS · Windows"
                </text>
            </g>
        )
    }
}
