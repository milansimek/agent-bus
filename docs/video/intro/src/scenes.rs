//! 5-Act Director's Cut Scenes for the 20.0-second `agent-bus` Launch Video (1920x1080 @ 60 fps):
//! - Act 1 (0.0s .. 3.5s): Warm Porcelain kinetic word slams -> Electric Cobalt circular aperture wipe
//! - Act 2 (3.5s .. 8.5s): Pure Obsidian + SkSL spotlight + macro zoom pull-back -> local zero-daemon split demo
//! - Act 3 (8.5s .. 14.0s): Deep Highland Emerald + SkSL aurora + whip-pan -> 3D DoF focus-rack across tailnet hosts
//! - Act 4 (14.0s .. 17.0s): Beat-locked full-bleed slam montage -> SkSL converging tension tunnel -> 125ms vacuum breath
//! - Act 5 (17.0s .. 20.0s): Pure Obsidian sub-drop climax finale + anamorphic SkSL flare sweep + 1-line install

use fframes::{
    AudioMap, AudioTimestamp::*, AudioTrack, Duration, FFramesContext, Frame, Scene, Shader,
    ShaderUniforms, Svgr, Transform,
};

use crate::shaders::{
    SHADER_FINALE_FLARE, SHADER_LOCAL_SPOTLIGHT, SHADER_TAILNET_AURORA, SHADER_TENSION_TUNNEL,
};
use crate::timing::*;
use crate::ui::*;

// ============================================================================
// ACT 1 (0.0s .. 3.5s): KINETIC WORD SLAMS + CIRCULAR COBALT APERTURE WIPE
// ============================================================================

#[derive(Debug)]
pub struct Act1HookScene {
    pub has_voice: bool,
}

impl Scene for Act1HookScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(ACT1_DUR)
    }

    fn audio(&self) -> AudioMap<'_> {
        let mut tracks = vec![
            AudioTrack::new("accent_snap.wav", Second(A1_WORD2_AT)..Eof).gain_db(-9.5),
            AudioTrack::new("accent_snap.wav", Second(A1_WORD3_AT)..Eof).gain_db(-9.0),
            AudioTrack::new("aperture_whoosh.wav", Second(A1_WHOOSH_AT)..Eof).gain_db(-8.5),
            AudioTrack::new("sub_drop.wav", Second(A1_APERTURE_AT)..Eof).gain_db(-8.0),
        ];
        if self.has_voice {
            tracks.push(AudioTrack::new("vo_1.wav", Second(0.10)..Eof).voice());
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let global_t = ACT1_START + t;
        let pulse = beat_pulse(global_t);

        // Phase A (0.0s .. 1.75s): Frame 0 is ALREADY bold on Warm Studio Porcelain!
        let w1_scale = lerp_unclamped(1.07, 1.0, ease_out_cubic(progress(t, 0.0, 0.24)));

        let w2_s = spring_pop(t, A1_WORD2_AT);
        let w2_op = ease_out_cubic(progress(t, A1_WORD2_AT - 0.02, A1_WORD2_AT + 0.12));
        let w2_ty = lerp_unclamped(56.0, 0.0, w2_s);

        let w3_s = spring_pop(t, A1_WORD3_AT);
        let w3_op = ease_out_cubic(progress(t, A1_WORD3_AT - 0.02, A1_WORD3_AT + 0.12));
        let w3_ty = lerp_unclamped(56.0, 0.0, w3_s);

        // Subtle kinetic convergence punch just before the 1.75s Cobalt aperture wipe
        let pre_converge = ease_in_cubic(progress(t, 1.52, A1_APERTURE_AT + 0.08));
        let words_scale = lerp(1.0, 0.92, pre_converge);

        // Phase B (1.75s .. 3.50s): Circular Electric Cobalt (#1E44D8) Aperture Wipe
        let show_aperture = t >= A1_APERTURE_AT - 0.01;
        let ap_p = ease_out_expo(progress(t, A1_APERTURE_AT, A1_APERTURE_AT + 0.50));
        let aperture_r = (2.0 + ap_p * 1280.0).max(2.0);
        let ap_rim_op = if show_aperture && ap_p < 0.96 {
            (1.0 - ap_p) * 0.88
        } else {
            0.0
        };

        let logo_s = spring_pop(t, A1_APERTURE_AT + 0.04);
        let logo_scale = lerp_unclamped(0.68, 1.0, logo_s) * (1.0 + 0.024 * pulse);

        let title_op = ease_out_cubic(progress(t, A1_APERTURE_AT + 0.14, A1_APERTURE_AT + 0.36));
        let title_ty = lerp_unclamped(36.0, 0.0, spring_snap(t, A1_APERTURE_AT + 0.14));

        let sub_op = ease_out_cubic(progress(t, A1_APERTURE_AT + 0.28, A1_APERTURE_AT + 0.52));

        // Expanding beat-synced white rings around the glowing bus mark
        let ring1_p = ((t - A1_APERTURE_AT).max(0.0) * 0.78) % 1.0;
        let ring1_r = (86.0 + ring1_p * 190.0).max(2.0);
        let ring1_op = if t >= A1_APERTURE_AT {
            (1.0 - ring1_p) * (0.36 + 0.14 * pulse)
        } else {
            0.0
        };
        let ring2_p = (((t - A1_APERTURE_AT).max(0.0) + 0.5) * 0.78) % 1.0;
        let ring2_r = (86.0 + ring2_p * 190.0).max(2.0);
        let ring2_op = if t >= A1_APERTURE_AT + 0.25 {
            (1.0 - ring2_p) * (0.24 + 0.10 * pulse)
        } else {
            0.0
        };

        // 4 crisp pills springing in with SPRING_SNAPPY (balanced symmetric padding)
        let pill_specs: [(&str, f32, f32, &str, f32); 4] = [
            ("Claude Code", 417.0, 286.0, AMBER, A1_APERTURE_AT + 0.28),
            ("Antigravity", 731.0, 264.0, COBALT_CYAN, A1_APERTURE_AT + 0.37),
            ("OpenCode", 1023.0, 256.0, EMERALD_MINT, A1_APERTURE_AT + 0.46),
            ("Codex", 1307.0, 196.0, VIOLET, A1_APERTURE_AT + 0.55),
        ];

        let mut pill_nodes = Vec::with_capacity(4);
        for (label, px, pw, dot, at) in pill_specs {
            let py = spring_snappy(&frame, at, 38.0, 0.0);
            let op = ease_out_cubic(progress(t, at, at + 0.16));
            if op <= 0.01 {
                continue;
            }
            pill_nodes.push(fframes::svgr!(
                <g opacity={op} transform={Transform::translate(0.0, py)}>
                    <rect x={px} y="676" width={pw} height="74" rx="37" fill="#0B1B66" opacity="0.34" />
                    {status_pill(
                        px,
                        668.0,
                        pw,
                        74.0,
                        "#1431A8",
                        "#7DA2FF",
                        WHITE,
                        label,
                        Some(dot),
                        30.0,
                        false,
                    )}
                </g>
            ));
        }

        let cobalt_layer = if show_aperture {
            Some(fframes::svgr!(
                <g>
                    <defs>
                        <clipPath id="a1_aperture_clip">
                            <circle cx="960" cy="520" r={aperture_r} />
                        </clipPath>
                    </defs>
                    <g clip-path="url(#a1_aperture_clip)">
                        <rect width="1920" height="1080" fill="url(#ab_cobalt_stage)" />
                        <rect width="1920" height="1080" fill="url(#ab_dark_grid)" />

                        // Expanding studio pulse rings
                        <circle cx="960" cy="252" r={ring1_r} fill="none" stroke={WHITE} stroke-width="2.4" opacity={ring1_op} />
                        <circle cx="960" cy="252" r={ring2_r} fill="none" stroke={COBALT_CYAN} stroke-width="1.8" opacity={ring2_op} />

                        // Crisp white glowing two-way bus mark
                        {camera_rig(
                            960.0,
                            252.0,
                            logo_scale,
                            0.0,
                            0.0,
                            0.0,
                            bus_emblem(960.0, 252.0, 152.0, true),
                        )}

                        // Monumental White Wordmark
                        <g opacity={title_op} transform={Transform::translate(0.0, title_ty)}>
                            <text
                                x="960"
                                y="486"
                                text-anchor="middle"
                                font-family={FONT_SANS}
                                font-weight="800"
                                font-size="148"
                                letter-spacing="-5.5"
                                fill={WHITE}
                            >"agent-bus"</text>
                        </g>

                        // Crisp subtitle
                        <g opacity={sub_op}>
                            <text
                                x="960"
                                y="572"
                                text-anchor="middle"
                                font-family={FONT_SANS}
                                font-weight="500"
                                font-size="40"
                                letter-spacing="-0.4"
                                fill={COBALT_PALE}
                            >"Live messaging for coding agents."</text>
                        </g>

                        // 4 agent pills springing in with SPRING_SNAPPY
                        {pill_nodes}
                    </g>
                    // Luminous cyan rim along the opening Cobalt aperture edge
                    <circle cx="960" cy="520" r={aperture_r} fill="none" stroke={COBALT_CYAN} stroke-width="8" opacity={ap_rim_op} />
                </g>
            ))
        } else {
            None
        };

        fframes::svgr!(
            <g>
                // Warm Studio Porcelain background (frame 0 already vivid!)
                <rect width="1920" height="1080" fill="url(#ab_porcelain_stage)" />
                <rect width="1920" height="1080" fill="url(#ab_porcelain_grid)" />

                // Giant 185px kinetic word slams
                {camera_rig(
                    960.0,
                    540.0,
                    words_scale,
                    0.0,
                    0.0,
                    0.0,
                    fframes::svgr!(
                        <g>
                            {camera_rig(
                                960.0,
                                310.0,
                                w1_scale,
                                0.0,
                                0.0,
                                0.0,
                                fframes::svgr!(
                                    <text
                                        x="960"
                                        y="366"
                                        text-anchor="middle"
                                        font-family={FONT_SANS}
                                        font-weight="800"
                                        font-size="185"
                                        letter-spacing="-7"
                                        fill={INK_DARK}
                                    >"STOP"</text>
                                ),
                            )}

                            <g opacity={w2_op} transform={Transform::translate(0.0, w2_ty)}>
                                <text
                                    x="960"
                                    y="578"
                                    text-anchor="middle"
                                    font-family={FONT_SANS}
                                    font-weight="800"
                                    font-size="185"
                                    letter-spacing="-7"
                                    fill={COBALT_ELECTRIC}
                                >"COPY-PASTING"</text>
                            </g>

                            <g opacity={w3_op} transform={Transform::translate(0.0, w3_ty)}>
                                <text
                                    x="960"
                                    y="790"
                                    text-anchor="middle"
                                    font-family={FONT_SANS}
                                    font-weight="800"
                                    font-size="185"
                                    letter-spacing="-8.5"
                                    fill={INK_DARK}
                                >"BETWEEN AGENTS."</text>
                            </g>
                        </g>
                    ),
                )}

                // Circular Cobalt aperture wipe reveal
                {cobalt_layer}
            </g>
        )
    }
}

// ============================================================================
// ACT 2 (3.5s .. 8.5s): LOCAL ZERO-DAEMON MODE + MACRO ZOOM PULL-BACK
// ============================================================================

pub struct Act2LocalScene {
    pub has_voice: bool,
    spotlight: Shader,
}

impl std::fmt::Debug for Act2LocalScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Act2LocalScene").finish()
    }
}

impl Act2LocalScene {
    pub fn new(has_voice: bool) -> Self {
        Self {
            has_voice,
            spotlight: Shader::sksl(SHADER_LOCAL_SPOTLIGHT),
        }
    }
}

impl Scene for Act2LocalScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(ACT2_DUR)
    }

    fn audio(&self) -> AudioMap<'_> {
        let mut tracks = vec![
            AudioTrack::new("packet_ping.wav", Second(A2_PKT1_START)..Eof).gain_db(-10.0),
            AudioTrack::new("accent_snap.wav", Second(A2_PKT1_END)..Eof).gain_db(-9.5),
            AudioTrack::new("packet_ping.wav", Second(A2_PKT2_START)..Eof).gain_db(-10.0),
            AudioTrack::new("accent_snap.wav", Second(A2_PKT2_END)..Eof).gain_db(-9.5),
        ];
        if self.has_voice {
            tracks.push(AudioTrack::new("vo_2.wav", Second(0.10)..Eof).voice());
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let global_t = ACT2_START + t;
        let pulse = beat_pulse(global_t);

        // Macro angled hero terminal zoom (1.45x, -1.6 deg) pulling back smoothly to full split stage
        let pull_p = ease_in_out_cubic(progress(t, 0.0, A2_PULLBACK_END));
        let cam_scale = lerp(1.45, 1.0, pull_p);
        let cam_rot = lerp(-1.6, 0.0, pull_p);
        let cam_pan_x = lerp(240.0, 0.0, pull_p);
        let cam_pan_y = lerp(-20.0, 0.0, pull_p);

        // Packet 1 (Right -> Center 0001.json -> Left) & Packet 2 (Left -> Center 0002.json -> Right)
        let pkt1_p = ease_in_out_cubic(progress(t, A2_PKT1_START, A2_PKT1_END));
        let pkt1_active = t >= A2_PKT1_START && t <= A2_PKT1_END;
        let woken = t >= A2_PKT1_END;

        let pkt2_p = ease_in_out_cubic(progress(t, A2_PKT2_START, A2_PKT2_END));
        let pkt2_active = t >= A2_PKT2_START && t <= A2_PKT2_END;
        let replied = t >= A2_PKT2_END;

        // Dynamic SkSL spotlight tracking the action across the stage
        let focus_x = if pkt1_active {
            lerp(0.76, 0.24, pkt1_p)
        } else if pkt2_active {
            lerp(0.24, 0.76, pkt2_p)
        } else if replied {
            0.74
        } else if woken {
            0.24
        } else {
            lerp(0.24, 0.72, ease_in_out_cubic(progress(t, 0.55, 1.45)))
        };
        let wake_amt = if woken {
            ease_out_cubic(progress(t, A2_PKT1_END, A2_PKT1_END + 0.35))
        } else {
            0.0
        };

        let bg_layer = self.spotlight.draw(
            &frame,
            ShaderUniforms::new()
                .float("uTime", t)
                .float("uFocusX", focus_x)
                .float("uWake", wake_amt)
                .float("uBeat", pulse),
        );

        let header_op = ease_out_cubic(progress(t, 0.50, 1.05));
        let header_ty = lerp(-20.0, 0.0, header_op);

        // Left terminal wake glow & content animations
        let left_border = if woken { EMERALD_MINT } else { DARK_BORDER_STRONG };
        let wake_flash = if woken {
            (1.0 - progress(t, A2_PKT1_END, A2_PKT1_END + 0.45)) * 0.85
        } else {
            0.0
        };
        let msg_in_op = ease_out_cubic(progress(t, A2_PKT1_END, A2_PKT1_END + 0.22));
        let msg_in_ty = lerp_unclamped(22.0, 0.0, spring_snap(t, A2_PKT1_END));

        let reply_cmd = typed_text(
            "$ agent-bus send --reply-to 1",
            t,
            A2_REPLY_TYPE_START,
            A2_REPLY_TYPE_END,
        );
        let reply_body_op = ease_out_cubic(progress(t, A2_REPLY_TYPE_END - 0.08, A2_REPLY_TYPE_END + 0.14));

        // Right terminal animations
        let right_border = if replied {
            EMERALD_MINT
        } else if t >= A2_CMD_TYPE_START && !woken {
            AMBER
        } else {
            DARK_BORDER_STRONG
        };
        let send_cmd = typed_text(
            "$ agent-bus send agy-backend",
            t,
            A2_CMD_TYPE_START,
            A2_CMD_TYPE_END,
        );
        let send_body_op = ease_out_cubic(progress(t, A2_CMD_TYPE_END - 0.12, A2_CMD_TYPE_END + 0.10));
        let queued_op = ease_out_cubic(progress(t, A2_PKT1_START + 0.10, A2_PKT1_START + 0.30));
        let reply_in_op = ease_out_cubic(progress(t, A2_PKT2_END, A2_PKT2_END + 0.22));
        let reply_in_ty = lerp_unclamped(22.0, 0.0, spring_snap(t, A2_PKT2_END));

        // Center atomic inbox animations
        let inbox_file = if t >= A2_PKT2_START + 0.25 {
            "0002.json"
        } else {
            "0001.json"
        };
        let inbox_pulse = if (pkt1_active && pkt1_p > 0.35 && pkt1_p < 0.70)
            || (pkt2_active && pkt2_p > 0.35 && pkt2_p < 0.70)
        {
            1.0
        } else {
            0.0
        };
        let inbox_border = if t >= A2_PKT2_START {
            EMERALD_MINT
        } else if t >= A2_PKT1_START {
            COBALT_CYAN
        } else {
            DARK_BORDER_STRONG
        };
        let inbox_scale = 1.0 + 0.06 * inbox_pulse + 0.015 * pulse;

        // Luminous packet 1 arching cleanly above center inbox (Right 1112,462 -> Q 960,382 -> Left 808,462)
        let pkt1_el = if pkt1_active {
            let u = pkt1_p;
            let inv = 1.0 - u;
            let px = inv * inv * 1112.0 + 2.0 * inv * u * 960.0 + u * u * 808.0;
            let py = inv * inv * 462.0 + 2.0 * inv * u * 382.0 + u * u * 462.0;
            let u_tail = (u - 0.14).max(0.0);
            let inv_t = 1.0 - u_tail;
            let tx = inv_t * inv_t * 1112.0 + 2.0 * inv_t * u_tail * 960.0 + u_tail * u_tail * 808.0;
            let ty = inv_t * inv_t * 462.0 + 2.0 * inv_t * u_tail * 382.0 + u_tail * u_tail * 462.0;
            Some(fframes::svgr!(
                <g>
                    <line x1={tx} y1={ty} x2={px} y2={py} stroke={COBALT_CYAN} stroke-width="7" stroke-linecap="round" opacity="0.72" />
                    <circle cx={px} cy={py} r="24" fill={COBALT_CYAN} opacity="0.30" />
                    <circle cx={px} cy={py} r="10" fill={WHITE} />
                </g>
            ))
        } else {
            None
        };

        // Luminous packet 2 arching cleanly below center inbox (Left 808,660 -> Q 960,740 -> Right 1112,660)
        let pkt2_el = if pkt2_active {
            let u = pkt2_p;
            let inv = 1.0 - u;
            let px = inv * inv * 808.0 + 2.0 * inv * u * 960.0 + u * u * 1112.0;
            let py = inv * inv * 660.0 + 2.0 * inv * u * 740.0 + u * u * 660.0;
            let u_tail = (u - 0.14).max(0.0);
            let inv_t = 1.0 - u_tail;
            let tx = inv_t * inv_t * 808.0 + 2.0 * inv_t * u_tail * 960.0 + u_tail * u_tail * 1112.0;
            let ty = inv_t * inv_t * 660.0 + 2.0 * inv_t * u_tail * 740.0 + u_tail * u_tail * 660.0;
            Some(fframes::svgr!(
                <g>
                    <line x1={tx} y1={ty} x2={px} y2={py} stroke={EMERALD_MINT} stroke-width="7" stroke-linecap="round" opacity="0.72" />
                    <circle cx={px} cy={py} r="24" fill={EMERALD_MINT} opacity="0.30" />
                    <circle cx={px} cy={py} r="10" fill={WHITE} />
                </g>
            ))
        } else {
            None
        };

        // Right terminal reveals cleanly once macro zoom has pulled back inside the 1920px viewport
        let right_op = ease_out_cubic(progress(t, 0.86, 1.14));

        // Left status pills
        let left_status = if woken {
            status_pill(
                98.0,
                326.0,
                348.0,
                52.0,
                EMERALD_SOFT_DARK,
                EMERALD_MINT,
                EMERALD_MINT,
                "WOKEN IN 16ms",
                Some(EMERALD_MINT),
                28.0,
                true,
            )
        } else {
            fframes::svgr!(
                <g>
                    {status_pill(
                        98.0,
                        326.0,
                        270.0,
                        52.0,
                        EMERALD_SOFT_DARK,
                        EMERALD_BORDER,
                        EMERALD_MINT,
                        "listening",
                        Some(EMERALD_MINT),
                        28.0,
                        true,
                    )}
                    {status_pill(
                        386.0,
                        326.0,
                        366.0,
                        52.0,
                        DARK_WELL,
                        DARK_BORDER,
                        INK_LIGHT_MUTED,
                        "0% CPU · inotify",
                        None,
                        28.0,
                        true,
                    )}
                </g>
            )
        };

        // Right status pill
        let right_status = if replied {
            status_pill(
                1146.0,
                326.0,
                328.0,
                52.0,
                EMERALD_SOFT_DARK,
                EMERALD_MINT,
                EMERALD_MINT,
                "REPLY #2 LIVE",
                Some(EMERALD_MINT),
                28.0,
                true,
            )
        } else {
            status_pill(
                1146.0,
                326.0,
                220.0,
                52.0,
                AMBER_SOFT_DARK,
                AMBER,
                AMBER,
                "active",
                Some(AMBER),
                28.0,
                true,
            )
        };

        let left_msg_box = if msg_in_op > 0.01 {
            Some(fframes::svgr!(
                <g opacity={msg_in_op} transform={Transform::translate(0.0, msg_in_ty)}>
                    // Uniform hairline rounded inset card (ZERO colored side bars!)
                    <rect x="98" y="514" width="676" height="142" rx="20" fill={COBALT_SOFT_DARK} stroke={COBALT_CYAN} stroke-opacity="0.72" stroke-width="1.6" />
                    <text x="126" y="564" font-family={FONT_MONO} font-weight="700" font-size="28" fill={COBALT_CYAN}>
                        "from claude-frontend  ·  #1"
                    </text>
                    <text x="126" y="618" font-family={FONT_SANS} font-weight="600" font-size="32" fill={WHITE}>
                        "\"Auth API ready on /v2?\""
                    </text>
                </g>
            ))
        } else {
            None
        };

        let left_reply_el = if t >= A2_REPLY_TYPE_START {
            Some(fframes::svgr!(
                <g>
                    <text x="98" y="724" font-family={FONT_MONO} font-weight="700" font-size="28" fill={EMERALD_MINT}>
                        {reply_cmd}
                    </text>
                    <text x="126" y="776" font-family={FONT_SANS} font-weight="600" font-size="30" fill={EMERALD_PALE} opacity={reply_body_op}>
                        "\"Live! All tests green.\""
                    </text>
                </g>
            ))
        } else {
            None
        };

        let right_send_el = if t >= A2_CMD_TYPE_START {
            Some(fframes::svgr!(
                <g>
                    <text x="1146" y="446" font-family={FONT_MONO} font-weight="700" font-size="28" fill={AMBER}>
                        {send_cmd}
                    </text>
                    <text x="1174" y="502" font-family={FONT_SANS} font-weight="600" font-size="30" fill={WHITE} opacity={send_body_op}>
                        "\"Auth API ready on /v2?\""
                    </text>
                    <text x="1146" y="564" font-family={FONT_MONO} font-weight="600" font-size="28" fill={COBALT_CYAN} opacity={queued_op}>
                        "queued #1  ->  0001.json"
                    </text>
                </g>
            ))
        } else {
            None
        };

        let right_reply_box = if reply_in_op > 0.01 {
            Some(fframes::svgr!(
                <g opacity={reply_in_op} transform={Transform::translate(0.0, reply_in_ty)}>
                    <rect x="1146" y="628" width="676" height="148" rx="20" fill={EMERALD_SOFT_DARK} stroke={EMERALD_MINT} stroke-opacity="0.80" stroke-width="1.6" />
                    <text x="1174" y="680" font-family={FONT_MONO} font-weight="700" font-size="28" fill={EMERALD_MINT}>
                        "reply #2  ·  agy-backend"
                    </text>
                    <text x="1174" y="736" font-family={FONT_SANS} font-weight="600" font-size="32" fill={WHITE}>
                        "\"Live! All tests green.\""
                    </text>
                </g>
            ))
        } else {
            None
        };

        let right_terminal_el = if right_op > 0.01 {
            Some(fframes::svgr!(
                <g opacity={right_op}>
                    {studio_card(1112.0, 214.0, 744.0, 704.0, 28.0, DARK_CARD_BG, right_border, if replied { 2.4 } else { 1.6 })}
                    <rect x="1114" y="216" width="740" height="82" rx="26" fill={DARK_CARD_HEADER} />
                    <rect x="1114" y="272" width="740" height="26" fill={DARK_CARD_HEADER} />
                    <line x1="1114" y1="298" x2="1854" y2="298" stroke={DARK_BORDER} stroke-width="1.4" />
                    <circle cx="1152" cy="257" r="8" fill="#FB7185" />
                    <circle cx="1180" cy="257" r="8" fill="#FBBF24" />
                    <circle cx="1208" cy="257" r="8" fill="#34D399" />
                    <text x="1242" y="268" font-family={FONT_SANS} font-weight="800" font-size="32" fill={WHITE}>
                        "Claude Code"
                    </text>
                    {status_pill(1498.0, 231.0, 330.0, 52.0, AMBER_SOFT_DARK, AMBER, AMBER, "claude-frontend", None, 28.0, true)}

                    {right_status}
                    {right_send_el}
                    {right_reply_box}
                </g>
            ))
        } else {
            None
        };

        fframes::svgr!(
            <g>
                <image href={bg_layer.href()} x="0" y="0" width="1920" height="1080" />
                <rect width="1920" height="1080" fill="url(#ab_dark_grid)" />

                // Editorial header (fades in smoothly during pull-back)
                <g opacity={header_op} transform={Transform::translate(0.0, header_ty)}>
                    <text x="960" y="108" text-anchor="middle" font-family={FONT_SANS} font-weight="800" font-size="58" letter-spacing="-2" fill={WHITE}>
                        "Local mode · Zero daemon."
                    </text>
                    <text x="960" y="158" text-anchor="middle" font-family={FONT_MONO} font-weight="500" font-size="28" fill={INK_LIGHT_MUTED}>
                        "Atomic file inbox  ·  0% idle CPU  ·  inotify wakeup"
                    </text>
                </g>

                // Split-stage wrapped in smooth macro zoom pull-back camera rig
                {camera_rig(
                    450.0,
                    540.0,
                    cam_scale,
                    cam_rot,
                    cam_pan_x,
                    cam_pan_y,
                    fframes::svgr!(
                        <g>
                            // Arched luminous signal rails cleanly above & below center atomic inbox
                            <path d="M 1112 462 Q 960 382 808 462" fill="none" stroke={COBALT_CYAN} stroke-opacity={0.44 * right_op} stroke-width="3.2" stroke-dasharray="10 10" />
                            <path d="M 808 660 Q 960 740 1112 660" fill="none" stroke={EMERALD_MINT} stroke-opacity={0.44 * right_op} stroke-width="3.2" stroke-dasharray="10 10" />

                            // LEFT TERMINAL: Antigravity · agy-backend
                            {studio_card(64.0, 214.0, 744.0, 704.0, 28.0, DARK_CARD_BG, left_border, if woken { 2.4 } else { 1.6 })}
                            <rect x="64" y="214" width="744" height="704" rx="28" fill="none" stroke={EMERALD_MINT} stroke-width="5" opacity={wake_flash} />
                            // Terminal top header bar
                            <rect x="66" y="216" width="740" height="82" rx="26" fill={DARK_CARD_HEADER} />
                            <rect x="66" y="272" width="740" height="26" fill={DARK_CARD_HEADER} />
                            <line x1="66" y1="298" x2="806" y2="298" stroke={DARK_BORDER} stroke-width="1.4" />
                            <circle cx="104" cy="257" r="8" fill="#FB7185" />
                            <circle cx="132" cy="257" r="8" fill="#FBBF24" />
                            <circle cx="160" cy="257" r="8" fill="#34D399" />
                            <text x="194" y="268" font-family={FONT_SANS} font-weight="800" font-size="32" fill={WHITE}>
                                "Antigravity"
                            </text>
                            {status_pill(500.0, 231.0, 280.0, 52.0, COBALT_SOFT_DARK, COBALT_LIGHT, COBALT_CYAN, "agy-backend", None, 28.0, true)}

                            {left_status}

                            // Terminal commands
                            <text x="98" y="438" font-family={FONT_MONO} font-weight="700" font-size="28" fill={COBALT_LIGHT}>
                                "$ agent-bus wait agy-backend"
                            </text>
                            <text x="126" y="484" font-family={FONT_MONO} font-weight="500" font-size="28" fill={INK_LIGHT_MUTED}>
                                "blocking on inotify..."
                            </text>

                            {left_msg_box}
                            {left_reply_el}

                            // RIGHT TERMINAL: Claude Code · claude-frontend
                            {right_terminal_el}

                            // CENTER ATOMIC INBOX NODE
                            {camera_rig(
                                960.0,
                                560.0,
                                inbox_scale,
                                0.0,
                                0.0,
                                0.0,
                                fframes::svgr!(
                                    <g opacity={ease_out_cubic(progress(t, 0.65, 1.05))}>
                                        {studio_card(842.0, 446.0, 236.0, 228.0, 28.0, "#0D1528", inbox_border, 2.2)}
                                        <text x="960" y="504" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={INK_LIGHT_MUTED}>
                                            "INBOX"
                                        </text>
                                        <rect x="866" y="528" width="188" height="64" rx="16" fill={DARK_WELL} stroke={inbox_border} stroke-width="1.4" />
                                        <text x="960" y="570" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={WHITE}>
                                            {inbox_file}
                                        </text>
                                        <text x="960" y="642" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={EMERALD_MINT}>
                                            "atomic"
                                        </text>
                                    </g>
                                ),
                            )}

                            // Streaking luminous packets
                            {pkt1_el}
                            {pkt2_el}
                        </g>
                    ),
                )}
            </g>
        )
    }
}

// ============================================================================
// ACT 3 (8.5s .. 14.0s): MULTI-MACHINE TAILNET MODE + WHIP-PAN + 3D DOF RACK
// ============================================================================

pub struct Act3TailnetScene {
    pub has_voice: bool,
    aurora: Shader,
}

impl std::fmt::Debug for Act3TailnetScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Act3TailnetScene").finish()
    }
}

impl Act3TailnetScene {
    pub fn new(has_voice: bool) -> Self {
        Self {
            has_voice,
            aurora: Shader::sksl(SHADER_TAILNET_AURORA),
        }
    }
}

impl Scene for Act3TailnetScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(ACT3_DUR)
    }

    fn audio(&self) -> AudioMap<'_> {
        let mut tracks = vec![
            AudioTrack::new("whip_pan.wav", Second(0.0)..Eof).gain_db(-7.5),
            AudioTrack::new("packet_ping.wav", Second(A3_RACK_HUB_AT - 0.12)..Eof).gain_db(-9.0),
            AudioTrack::new("packet_ping.wav", Second(A3_RACK_UNITY_AT - 0.12)..Eof).gain_db(-9.0),
            AudioTrack::new("accent_snap.wav", Second(A3_RACK_UNITY_AT + 0.22)..Eof).gain_db(-9.0),
        ];
        if self.has_voice {
            tracks.push(AudioTrack::new("vo_3.wav", Second(0.18)..Eof).voice());
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let global_t = ACT3_START + t;
        let pulse = beat_pulse(global_t);

        // Whip-pan horizontal motion-blur cut into Deep Highland Emerald
        let whip_p = ease_out_expo(progress(t, 0.0, 0.24));
        let whip_x = lerp(160.0, 0.0, whip_p);
        let use_whip_blur = t < A3_WHIP_END;

        // 3D Optical Depth-of-Field Focus-Rack across 3 host cards:
        //   0.00 .. 1.75s: Focus on milan-ws (0.0)
        //   1.75 .. 3.55s: Rack to center hub shared-services (1.0)
        //   3.55 .. 5.50s: Rack to remote unity-dev4 (2.0)
        let rack1 = spring_snap(t, A3_RACK_HUB_AT).clamp(0.0, 1.04);
        let rack2 = spring_snap(t, A3_RACK_UNITY_AT).clamp(0.0, 1.04);
        let cam_focus = rack1 + rack2;

        struct HostSpec<'s> {
            role: &'s str,
            host: &'s str,
            agent: &'s str,
            detail: &'s str,
            action: &'s str,
            accent: &'s str,
            pill_bg: &'s str,
            rgb: (f32, f32, f32),
        }

        let hosts = [
            HostSpec {
                role: "WORKSTATION",
                host: "milan-ws",
                agent: "agy-backend",
                detail: "POST /send · HTTPS",
                action: "Sending over Tailscale",
                accent: COBALT_CYAN,
                pill_bg: COBALT_SOFT_DARK,
                rgb: (0.22, 0.74, 0.97),
            },
            HostSpec {
                role: "TAILNET HUB",
                host: "shared-services",
                agent: "agent-bus serve",
                detail: "6 MB RAM · 0% idle CPU",
                action: "Long-poll fan-out",
                accent: EMERALD_MINT,
                pill_bg: EMERALD_SOFT_DARK,
                rgb: (0.20, 0.83, 0.60),
            },
            HostSpec {
                role: "REMOTE HOST",
                host: "unity-dev4",
                agent: "agy-unity",
                detail: "Woken via Tailscale",
                action: "Instant wake · live",
                accent: AMBER,
                pill_bg: AMBER_SOFT_DARK,
                rgb: (0.96, 0.62, 0.04),
            },
        ];

        // Smoothly blend aurora accent RGB with cam_focus
        let f_clamped = cam_focus.clamp(0.0, 2.0);
        let seg_i = (f_clamped.floor() as usize).min(1);
        let seg_frac = (f_clamped - (seg_i as f32)).clamp(0.0, 1.0);
        let rgb_a = hosts[seg_i].rgb;
        let rgb_b = hosts[seg_i + 1].rgb;
        let cur_rgb = (
            lerp(rgb_a.0, rgb_b.0, seg_frac),
            lerp(rgb_a.1, rgb_b.1, seg_frac),
            lerp(rgb_a.2, rgb_b.2, seg_frac),
        );

        let bg_layer = self.aurora.draw(
            &frame,
            ShaderUniforms::new()
                .float("uTime", t)
                .float("uCamPan", cam_focus)
                .float3("uAccent", cur_rgb.0, cur_rgb.1, cur_rgb.2)
                .float("uBeat", pulse),
        );

        // Sort 3 host cards back-to-front by distance from focal plane (true 3D painter's order!)
        let mut order: Vec<(usize, f32)> = (0..3)
            .map(|i| (i, ((i as f32) - cam_focus).abs()))
            .collect();
        order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut card_layers = Vec::with_capacity(3);
        for (i, abs_d) in order {
            let h = &hosts[i];
            let dist = (i as f32) - cam_focus;
            let sign = if dist < 0.0 { -1.0 } else { 1.0 };

            // Non-linear 3D perspective spacing (always 100% inside 0..1920!)
            let offset_x = sign * (abs_d.min(1.0) * 485.0 + (abs_d - 1.0).max(0.0) * 185.0);
            let sx = 960.0 + offset_x;
            let sy = 560.0 - abs_d.min(2.0) * 18.0;

            // Active focused card surges to 1.28x razor-sharp focus; others recede into bokeh!
            let focus_w = (1.0 - abs_d / 0.85).clamp(0.0, 1.0);
            let sc = lerp(0.66, 1.28, ease_out_cubic((1.0 - abs_d / 2.0).clamp(0.0, 1.0)))
                * (1.0 + 0.018 * pulse * focus_w);
            let op = lerp(0.50, 1.0, (1.0 - abs_d / 2.1).clamp(0.0, 1.0));

            let is_sharp_hero = abs_d < 0.28;
            let is_mid_blur = !is_sharp_hero && abs_d < 1.32;

            let card_w = 596.0_f32;
            let card_h = 396.0_f32;
            let cx0 = sx - card_w * 0.5;
            let cy0 = sy - card_h * 0.5;

            let border_col = if is_sharp_hero { h.accent } else { EMERALD_BORDER };
            let border_w = if is_sharp_hero { 2.4 } else { 1.6 };

            let card_svg = camera_rig(
                sx,
                sy,
                sc,
                0.0,
                0.0,
                0.0,
                fframes::svgr!(
                    <g>
                        // Clean uniform-bordered Deep Emerald studio host card (ZERO colored side bars!)
                        {studio_card(cx0, cy0, card_w, card_h, 30.0, EMERALD_CARD, border_col, border_w)}

                        // Role badge pill
                        {status_pill(
                            cx0 + 34.0,
                            cy0 + 32.0,
                            306.0,
                            52.0,
                            h.pill_bg,
                            h.accent,
                            h.accent,
                            h.role,
                            Some(h.accent),
                            28.0,
                            true,
                        )}

                        // Hostname headline
                        <text
                            x={cx0 + 34.0}
                            y={cy0 + 148.0}
                            font-family={FONT_SANS}
                            font-weight="800"
                            font-size="48"
                            letter-spacing="-1.6"
                            fill={WHITE}
                        >{h.host}</text>

                        // Agent / daemon line
                        <text
                            x={cx0 + 34.0}
                            y={cy0 + 202.0}
                            font-family={FONT_MONO}
                            font-weight="700"
                            font-size="30"
                            fill={h.accent}
                        >{h.agent}</text>

                        // Clean inset detail well (uniform border, NO side bar!)
                        <rect
                            x={cx0 + 34.0}
                            y={cy0 + 232.0}
                            width={card_w - 68.0}
                            height="128"
                            rx="20"
                            fill={EMERALD_WELL}
                            stroke={EMERALD_BORDER}
                            stroke-width="1.4"
                        />
                        <text
                            x={cx0 + 58.0}
                            y={cy0 + 286.0}
                            font-family={FONT_MONO}
                            font-weight="600"
                            font-size="28"
                            fill={EMERALD_PALE}
                        >{h.detail}</text>
                        <text
                            x={cx0 + 58.0}
                            y={cy0 + 334.0}
                            font-family={FONT_SANS}
                            font-weight="600"
                            font-size="28"
                            fill={WHITE}
                        >{h.action}</text>
                    </g>
                ),
            );

            let wrapped = if is_sharp_hero {
                fframes::svgr!(<g opacity={op}>{card_svg}</g>)
            } else if is_mid_blur {
                fframes::svgr!(<g opacity={op} filter="url(#ab_dof_mid)">{card_svg}</g>)
            } else {
                fframes::svgr!(<g opacity={op} filter="url(#ab_dof_far)">{card_svg}</g>)
            };
            card_layers.push(wrapped);
        }

        // Bottom live tailnet route rail (milan-ws <-> shared-services <-> unity-dev4)
        let pkt_hop1_p = ease_in_out_cubic(progress(t, 1.15, 1.95));
        let pkt_hop1_on = t >= 1.15 && t <= 1.95;
        let pkt_hop2_p = ease_in_out_cubic(progress(t, 2.95, 3.75));
        let pkt_hop2_on = t >= 2.95 && t <= 3.75;

        let hop1_el = if pkt_hop1_on {
            let px = lerp(520.0, 960.0, pkt_hop1_p);
            Some(fframes::svgr!(
                <g>
                    <circle cx={px} cy="936" r="22" fill={COBALT_CYAN} opacity="0.34" />
                    <circle cx={px} cy="936" r="9" fill={WHITE} />
                </g>
            ))
        } else {
            None
        };
        let hop2_el = if pkt_hop2_on {
            let px = lerp(960.0, 1400.0, pkt_hop2_p);
            Some(fframes::svgr!(
                <g>
                    <circle cx={px} cy="936" r="22" fill={EMERALD_MINT} opacity="0.34" />
                    <circle cx={px} cy="936" r="9" fill={WHITE} />
                </g>
            ))
        } else {
            None
        };

        let stage_content = fframes::svgr!(
            <g transform={Transform::translate(whip_x, 0.0)}>
                // Crisp editorial title
                <text x="960" y="114" text-anchor="middle" font-family={FONT_SANS} font-weight="800" font-size="76" letter-spacing="-2.6" fill={WHITE}>
                    "Now across machines."
                </text>
                <text x="960" y="174" text-anchor="middle" font-family={FONT_MONO} font-weight="600" font-size="32" fill={EMERALD_MINT}>
                    "agent-bus serve  ·  Tailscale / WireGuard"
                </text>

                // 3D painter-sorted host cards with optical Gaussian bokeh DoF
                {card_layers}

                // Subtle tailnet route bar along lower stage
                <line x1="520" y1="936" x2="1400" y2="936" stroke={EMERALD_MINT} stroke-opacity="0.35" stroke-width="4" stroke-dasharray="12 10" />
                <circle cx="520" cy="936" r="10" fill={if cam_focus < 0.5 { COBALT_CYAN } else { EMERALD_BORDER }} />
                <circle cx="960" cy="936" r="10" fill={if (0.5..1.5).contains(&cam_focus) { EMERALD_MINT } else { EMERALD_BORDER }} />
                <circle cx="1400" cy="936" r="10" fill={if cam_focus >= 1.5 { AMBER } else { EMERALD_BORDER }} />
                {hop1_el}
                {hop2_el}

                <text x="520" y="992" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={if cam_focus < 0.5 { WHITE } else { EMERALD_PALE }}>
                    "milan-ws"
                </text>
                <text x="960" y="992" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={if (0.5..1.5).contains(&cam_focus) { WHITE } else { EMERALD_PALE }}>
                    "shared-services"
                </text>
                <text x="1400" y="992" text-anchor="middle" font-family={FONT_MONO} font-weight="700" font-size="28" fill={if cam_focus >= 1.5 { WHITE } else { EMERALD_PALE }}>
                    "unity-dev4"
                </text>
            </g>
        );

        fframes::svgr!(
            <g>
                <image href={bg_layer.href()} x="0" y="0" width="1920" height="1080" />
                {if use_whip_blur {
                    fframes::svgr!(<g filter="url(#ab_whip_blur)">{stage_content}</g>)
                } else {
                    stage_content
                }}
            </g>
        )
    }
}

// ============================================================================
// ACT 4 (14.0s .. 17.0s): SLAM MONTAGE + SKSL TENSION TUNNEL + 125ms VACUUM
// ============================================================================

pub struct Act4MontageScene {
    tunnel: Shader,
}

impl std::fmt::Debug for Act4MontageScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Act4MontageScene").finish()
    }
}

impl Act4MontageScene {
    pub fn new() -> Self {
        Self {
            tunnel: Shader::sksl(SHADER_TENSION_TUNNEL),
        }
    }
}

impl Scene for Act4MontageScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(ACT4_DUR)
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::from([
            AudioTrack::new("accent_snap.wav", Second(A4_SLAM1_AT)..Eof).gain_db(-7.5),
            AudioTrack::new("accent_snap.wav", Second(A4_SLAM2_AT)..Eof).gain_db(-7.5),
            AudioTrack::new("accent_snap.wav", Second(A4_SLAM3_AT)..Eof).gain_db(-7.5),
            AudioTrack::new("riser_tension.wav", Second(A4_TUNNEL_AT)..Eof).gain_db(-9.5),
        ])
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let global_t = ACT4_START + t;
        let pulse = beat_pulse(global_t);

        // 125ms PURE VACUUM BREATH (local 2.875 .. 3.000s / global 16.875 .. 17.000s)
        if t >= A4_VACUUM_AT {
            let vt = t - A4_VACUUM_AT;
            let spark_r = lerp(8.0, 1.0, progress(vt, 0.0, 0.12)).max(1.0);
            let spark_op = (1.0 - progress(vt, 0.0, 0.12)) * 0.78;
            return fframes::svgr!(
                <g>
                    <rect width="1920" height="1080" fill="#04060A" />
                    <circle cx="960" cy="510" r={spark_r} fill={COBALT_CYAN} opacity={spark_op} />
                </g>
            );
        }

        // SKSL CONVERGING HYPERSPACE TENSION TUNNEL (local 2.10 .. 2.875s / global 16.10 .. 16.875s)
        if t >= A4_TUNNEL_AT {
            let rt = t - A4_TUNNEL_AT;
            let charge = ease_in_cubic(progress(rt, 0.0, A4_VACUUM_AT - A4_TUNNEL_AT));
            let bg_layer = self.tunnel.draw(
                &frame,
                ShaderUniforms::new()
                    .float("uTime", rt)
                    .float("uCharge", charge),
            );

            let mut rings = Vec::with_capacity(4);
            for i in 0..4 {
                let rp = (1.0 - ((rt * (1.8 + 2.2 * charge) + (i as f32) * 0.25) % 1.0)).clamp(0.0, 1.0);
                let rr = (68.0 + rp * 540.0).max(2.0);
                let rop = (1.0 - rp) * (0.30 + 0.56 * charge);
                rings.push(fframes::svgr!(
                    <circle
                        cx="960"
                        cy="508"
                        r={rr}
                        fill="none"
                        stroke={if i % 2 == 0 { COBALT_CYAN } else { EMERALD_MINT }}
                        stroke-width={2.2 + 2.6 * charge}
                        opacity={rop}
                    />
                ));
            }

            let emblem_sc = lerp(0.72, 1.32, charge);
            let emblem_op = ease_out_cubic(progress(rt, 0.0, 0.18));

            return fframes::svgr!(
                <g>
                    <image href={bg_layer.href()} x="0" y="0" width="1920" height="1080" />
                    {rings}
                    <g opacity={emblem_op}>
                        {camera_rig(
                            960.0,
                            508.0,
                            emblem_sc,
                            0.0,
                            0.0,
                            0.0,
                            bus_emblem(960.0, 508.0, 156.0, true),
                        )}
                    </g>
                    <text
                        x="960"
                        y="768"
                        text-anchor="middle"
                        font-family={FONT_MONO}
                        font-weight="700"
                        font-size="34"
                        letter-spacing="4"
                        fill={COBALT_PALE}
                        opacity={0.50 + 0.50 * charge}
                    >"LOCAL  ·  TAILNET  ·  INSTANT"</text>
                </g>
            );
        }

        // 3 BEAT-LOCKED FULL-BLEED TYPOGRAPHIC SLAMS (0.00..0.70, 0.70..1.40, 1.40..2.10)
        let (bg, fg, accent, pill_bg, pill_border, pill_fg, headline, sub, pill_w, mono_sub, start_t) =
            if t < A4_SLAM2_AT {
                (
                    "url(#ab_porcelain_stage)",
                    INK_DARK,
                    COBALT_ELECTRIC,
                    WHITE,
                    LIGHT_BORDER,
                    COBALT_ELECTRIC,
                    "ZERO DAEMON",
                    "by default",
                    360.0,
                    false,
                    A4_SLAM1_AT,
                )
            } else if t < A4_SLAM3_AT {
                (
                    "url(#ab_cobalt_stage)",
                    WHITE,
                    COBALT_CYAN,
                    "#132F9E",
                    COBALT_LIGHT,
                    WHITE,
                    "0% IDLE CPU",
                    "inotify  ·  long-poll",
                    560.0,
                    true,
                    A4_SLAM2_AT,
                )
            } else {
                (
                    "url(#ab_emerald_stage)",
                    EMERALD_MINT,
                    WHITE,
                    EMERALD_CARD,
                    EMERALD_MINT,
                    WHITE,
                    "ONE CONFIG",
                    "across your tailnet",
                    520.0,
                    false,
                    A4_SLAM3_AT,
                )
            };

        let st = t - start_t;
        let slam_s = spring_pop(st, 0.0);
        let text_sc =
            lerp_unclamped(1.16, 1.0, ease_out_cubic(progress(st, 0.0, 0.22))) * (1.0 + 0.018 * pulse);
        let sub_op = ease_out_cubic(progress(st, 0.05, 0.20));
        let flash_op = (1.0 - progress(st, 0.0, 0.14)) * 0.26;
        let shock_r = (140.0 + ease_out_cubic(progress(st, 0.0, 0.55)) * 700.0).max(2.0);
        let shock_op = (1.0 - progress(st, 0.0, 0.55)) * 0.36;

        fframes::svgr!(
            <g>
                <rect width="1920" height="1080" fill={bg} />
                <circle cx="960" cy="482" r={shock_r} fill="none" stroke={accent} stroke-width="4.5" opacity={shock_op} />

                {camera_rig(
                    960.0,
                    482.0,
                    text_sc,
                    0.0,
                    0.0,
                    0.0,
                    fframes::svgr!(
                        <text
                            x="960"
                            y="540"
                            text-anchor="middle"
                            font-family={FONT_SANS}
                            font-weight="800"
                            font-size="176"
                            letter-spacing="-6.5"
                            fill={fg}
                        >{headline}</text>
                    ),
                )}

                <g opacity={sub_op} transform={Transform::translate(0.0, lerp_unclamped(24.0, 0.0, slam_s))}>
                    {status_pill(
                        960.0 - pill_w * 0.5,
                        618.0,
                        pill_w,
                        78.0,
                        pill_bg,
                        pill_border,
                        pill_fg,
                        sub,
                        None,
                        36.0,
                        mono_sub,
                    )}
                </g>

                <rect width="1920" height="1080" fill={accent} opacity={flash_op} />
            </g>
        )
    }
}

// ============================================================================
// ACT 5 (17.0s .. 20.0s): SUB-DROP CLIMAX FINALE + ANAMORPHIC SKSL FLARE SWEEP
// ============================================================================

pub struct Act5FinaleScene {
    pub has_voice: bool,
    flare: Shader,
}

impl std::fmt::Debug for Act5FinaleScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Act5FinaleScene").finish()
    }
}

impl Act5FinaleScene {
    pub fn new(has_voice: bool) -> Self {
        Self {
            has_voice,
            flare: Shader::sksl(SHADER_FINALE_FLARE),
        }
    }
}

impl Scene for Act5FinaleScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(ACT5_DUR)
    }

    fn audio(&self) -> AudioMap<'_> {
        let mut tracks = vec![
            AudioTrack::new("sub_drop.wav", Second(0.0)..Eof).gain_db(-6.5),
            AudioTrack::new("accent_snap.wav", Second(A5_CMD_LOCK)..Eof).gain_db(-8.5),
        ];
        if self.has_voice {
            tracks.push(AudioTrack::new("vo_4.wav", Second(0.08)..Eof).voice());
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let global_t = ACT5_START + t;
        let pulse = beat_pulse(global_t);

        let drop_flash = (1.0 - ease_out_cubic(progress(t, 0.0, 0.52))).max(0.0);
        let sweep_p = ease_in_out_cubic(progress(t, 0.06, 2.35));
        let sweep_x = lerp(-0.18, 1.18, sweep_p);

        let bg_layer = self.flare.draw(
            &frame,
            ShaderUniforms::new()
                .float("uTime", t)
                .float("uDropFlash", drop_flash)
                .float("uSweepX", sweep_x)
                .float("uBeat", pulse),
        );

        // Explosive concentric sub-drop shockwave rings at t = 0.0..0.80s
        let mut drop_rings = Vec::with_capacity(2);
        if t < 0.82 {
            for i in 0..2 {
                let rp = progress(t, (i as f32) * 0.07, 0.70 + (i as f32) * 0.10);
                let rr = (110.0 + ease_out_cubic(rp) * 840.0).max(2.0);
                let rop = (1.0 - rp) * 0.56;
                drop_rings.push(fframes::svgr!(
                    <circle
                        cx="960"
                        cy="440"
                        r={rr}
                        fill="none"
                        stroke={if i == 0 { COBALT_CYAN } else { WHITE }}
                        stroke-width={if i == 0 { 4.5 } else { 2.2 }}
                        opacity={rop}
                    />
                ));
            }
        }

        // Emblem + wordmark spring slam right on sub-drop impact
        let logo_s = spring_pop(t, 0.0);
        let logo_sc = lerp_unclamped(0.76, 1.0, logo_s) * (1.0 + 0.018 * pulse);

        let title_sc = lerp_unclamped(1.12, 1.0, ease_out_expo(progress(t, 0.0, 0.30)));

        // Subtle breathing cyan halo around emblem
        let ring_p = (t * 0.52) % 1.0;
        let ring_r = (86.0 + ring_p * 185.0).max(2.0);
        let ring_op = (1.0 - ring_p) * 0.36;

        // Clean 1-line install command pill (minimum 28px JetBrains Mono, fits cleanly inside 1720px pill!)
        const CMD: &str =
            "curl -fsSL https://raw.githubusercontent.com/milansimek/agent-bus/main/install.sh | sh";
        let pill_s = spring_snap(t, 0.16);
        let pill_op = ease_out_cubic(progress(t, 0.12, 0.34));
        let cmd_slice = typed_text(CMD, t, A5_CMD_START, A5_CMD_LOCK);
        let chars_shown = cmd_slice.chars().count();
        let locked = t >= A5_CMD_LOCK;
        let lock_flash = if locked {
            (1.0 - progress(t, A5_CMD_LOCK, A5_CMD_LOCK + 0.50)) * 0.85
        } else {
            0.0
        };
        let cursor_op = if (t * 5.0).sin() > 0.0 { 0.95 } else { 0.20 };
        let pill_border = if locked { EMERALD_MINT } else { DARK_BORDER_STRONG };

        let footer_op = ease_out_cubic(progress(t, 0.36, 0.72));
        let footer_ty = lerp(20.0, 0.0, footer_op);

        fframes::svgr!(
            <g>
                <image href={bg_layer.href()} x="0" y="0" width="1920" height="1080" />
                {drop_rings}

                // Breathing cyan halo behind emblem
                <circle cx="960" cy="226" r={ring_r} fill="none" stroke={COBALT_CYAN} stroke-width="2.2" opacity={ring_op} />

                // Glowing agent-bus emblem
                {camera_rig(
                    960.0,
                    226.0,
                    logo_sc,
                    0.0,
                    0.0,
                    0.0,
                    bus_emblem(960.0, 226.0, 152.0, false),
                )}

                // Monumental agent-bus hero lockup
                {camera_rig(
                    960.0,
                    420.0,
                    title_sc,
                    0.0,
                    0.0,
                    0.0,
                    fframes::svgr!(
                        <text
                            x="960"
                            y="454"
                            text-anchor="middle"
                            font-family={FONT_SANS}
                            font-weight="800"
                            font-size="140"
                            letter-spacing="-5"
                            fill={WHITE}
                        >"agent-bus"</text>
                    ),
                )}

                // Sleek uniform-bordered 1-line install command pill (28px mono, balanced symmetric padding!)
                <g opacity={pill_op} transform={Transform::translate(0.0, lerp_unclamped(26.0, 0.0, pill_s))}>
                    <rect x="150" y="556" width="1620" height="104" rx="52" fill="#020409" opacity="0.72" />
                    <rect x="150" y="544" width="1620" height="104" rx="52" fill={DARK_CARD_BG} stroke={pill_border} stroke-width="2.0" />
                    <rect x="150" y="544" width="1620" height="104" rx="52" fill="none" stroke={EMERALD_MINT} stroke-width="4.5" opacity={lock_flash} />

                    <text x="200" y="607" font-family={FONT_MONO} font-weight="700" font-size="28" fill={EMERALD_MINT}>
                        "$"
                    </text>
                    <text x="236" y="607" font-family={FONT_MONO} font-weight="500" font-size="28" fill={INK_LIGHT}>
                        {cmd_slice}
                    </text>
                    <rect
                        x={244.0 + (chars_shown as f32) * 16.8}
                        y="580"
                        width="11"
                        height="32"
                        rx="2"
                        fill={COBALT_CYAN}
                        opacity={cursor_op}
                    />
                </g>

                // Crisp GitHub + MIT + v0.2.0 footer pill
                <g opacity={footer_op} transform={Transform::translate(0.0, footer_ty)}>
                    <rect x="366" y="726" width="1188" height="78" rx="39" fill={COBALT_SOFT_DARK} stroke={COBALT_CYAN} stroke-opacity="0.72" stroke-width="1.6" />
                    <text
                        x="960"
                        y="777"
                        text-anchor="middle"
                        font-family={FONT_MONO}
                        font-weight="700"
                        font-size="32"
                        fill="#BAE6FD"
                    >"github.com/milansimek/agent-bus  ·  MIT  ·  v0.2.0"</text>
                </g>
            </g>
        )
    }
}
