#!/usr/bin/env python3
"""Synthesize a 20.0-second 120 BPM 5-act studio launch score + studio SFX.

Outputs 48 kHz WAV files into `../media/`:
  - score_20s.wav       (stereo, 5 acts, exact 125 ms silence vacuum at 16.875s..17.000s)
  - sub_drop.wav        (stereo punchy sub-bass drop)
  - aperture_whoosh.wav (stereo silky air sweep)
  - whip_pan.wav        (stereo directional horizontal swoosh)
  - riser_tension.wav   (stereo accelerating harmonic riser)
  - accent_snap.wav     (stereo crisp transient click/snap)
  - packet_ping.wav     (stereo luminous crystalline ping)
"""

from __future__ import annotations

import math
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

SR = 48_000
TOTAL_SEC = 20.0
N_SAMPLES = int(round(TOTAL_SEC * SR))
MEDIA_DIR = Path(__file__).resolve().parent.parent / "media"


def midi_to_hz(midi: float) -> float:
    return 440.0 * (2.0 ** ((midi - 69.0) / 12.0))


def write_wav_stereo(path: Path, data: np.ndarray, loudnorm_i: float | None = None) -> None:
    """Write float32/float64 stereo array shaped (N, 2) to 16-bit PCM WAV."""
    clipped = np.clip(data, -0.98, 0.98)
    pcm = (clipped * 32767.0).astype(np.int16)

    if loudnorm_i is None:
        with wave.open(str(path), "wb") as wf:
            wf.setnchannels(2)
            wf.setsampwidth(2)
            wf.setframerate(SR)
            wf.writeframes(pcm.tobytes())
        return

    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as tmp:
        tmp_path = Path(tmp.name)
    try:
        with wave.open(str(tmp_path), "wb") as wf:
            wf.setnchannels(2)
            wf.setsampwidth(2)
            wf.setframerate(SR)
            wf.writeframes(pcm.tobytes())
        subprocess.run(
            [
                "ffmpeg",
                "-nostdin",
                "-y",
                "-v",
                "error",
                "-i",
                str(tmp_path),
                "-af",
                f"loudnorm=I={loudnorm_i}:TP=-1.5:LRA=8",
                "-ar",
                str(SR),
                "-ac",
                "2",
                "-c:a",
                "pcm_s16le",
                str(path),
            ],
            check=True,
        )
    finally:
        tmp_path.unlink(missing_ok=True)


def one_pole_lowpass(x: np.ndarray, cutoff_hz: float) -> np.ndarray:
    """Simple smooth low-pass filter implemented via FFT for clean zero-phase studio warmth."""
    freqs = np.fft.rfftfreq(len(x), d=1.0 / SR)
    spec = np.fft.rfft(x, axis=0)
    roll = 1.0 / np.sqrt(1.0 + (freqs / max(cutoff_hz, 20.0)) ** 4)
    if x.ndim == 2:
        roll = roll[:, None]
    return np.fft.irfft(spec * roll, n=len(x), axis=0)


def bandpass_fft(x: np.ndarray, lo_hz: float, hi_hz: float) -> np.ndarray:
    freqs = np.fft.rfftfreq(len(x), d=1.0 / SR)
    spec = np.fft.rfft(x, axis=0)
    hp = 1.0 / np.sqrt(1.0 + (max(lo_hz, 10.0) / np.maximum(freqs, 1.0)) ** 4)
    lp = 1.0 / np.sqrt(1.0 + (freqs / max(hi_hz, 40.0)) ** 4)
    mask = hp * lp
    if x.ndim == 2:
        mask = mask[:, None]
    return np.fft.irfft(spec * mask, n=len(x), axis=0)


def add_at(buf: np.ndarray, start_s: float, clip: np.ndarray, gain: float = 1.0) -> None:
    i0 = int(round(start_s * SR))
    if i0 >= len(buf):
        return
    i1 = min(len(buf), i0 + len(clip))
    if i1 <= 0:
        return
    src0 = max(0, -i0)
    dst0 = max(0, i0)
    n = i1 - dst0
    buf[dst0 : dst0 + n] += clip[src0 : src0 + n] * gain


def make_kick(dur_s: float = 0.24, punch: float = 1.0) -> np.ndarray:
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    # Pitch envelope 135Hz -> 48Hz
    freq = 48.0 + 92.0 * np.exp(-t * 34.0)
    phase = 2.0 * math.pi * np.cumsum(freq) / SR
    body = np.sin(phase) * np.exp(-t * 11.5)
    click = np.sin(2.0 * math.pi * 1650.0 * t) * np.exp(-t * 140.0) * 0.22 * punch
    mono = np.tanh((body * 1.15 + click) * 1.2) * 0.85
    return np.stack([mono, mono], axis=1)


def make_hat(dur_s: float = 0.06, bright: float = 0.7, pan: float = 0.0, rng: np.random.Generator | None = None) -> np.ndarray:
    rng = rng or np.random.default_rng(7)
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    noise = rng.standard_normal(n)
    env = np.exp(-t * (55.0 / max(bright, 0.3)))
    sig = bandpass_fft(noise, 5500.0, 14500.0) * env * 0.34
    l_g = math.cos((pan + 1.0) * math.pi * 0.25)
    r_g = math.sin((pan + 1.0) * math.pi * 0.25)
    return np.stack([sig * l_g, sig * r_g], axis=1)


def make_snare(dur_s: float = 0.16, rng: np.random.Generator | None = None) -> np.ndarray:
    rng = rng or np.random.default_rng(19)
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    body = np.sin(2.0 * math.pi * (195.0 - 50.0 * t / dur_s) * t) * np.exp(-t * 28.0) * 0.55
    noise = bandpass_fft(rng.standard_normal(n), 1400.0, 9500.0) * np.exp(-t * 24.0) * 0.45
    mono = np.tanh((body + noise) * 1.1) * 0.65
    return np.stack([mono, mono], axis=1)


def make_pluck(midi: float, dur_s: float = 0.36, pan: float = 0.0, warmth: float = 2800.0) -> np.ndarray:
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    f = midi_to_hz(midi)
    # Rich bell-like harmonic pluck
    sig = (
        0.58 * np.sin(2.0 * math.pi * f * t)
        + 0.26 * np.sin(2.0 * math.pi * 2.0 * f * t + 0.2)
        + 0.12 * np.sin(2.0 * math.pi * 3.0 * f * t)
        + 0.06 * np.sin(2.0 * math.pi * 4.0 * f * t)
    )
    attack = np.minimum(1.0, t / 0.006)
    decay = np.exp(-t * 8.5)
    sig = one_pole_lowpass(sig * attack * decay, warmth)
    l_g = math.cos((pan + 1.0) * math.pi * 0.25)
    r_g = math.sin((pan + 1.0) * math.pi * 0.25)
    return np.stack([sig * l_g, sig * r_g], axis=1)


def make_bass_note(midi: float, dur_s: float = 0.45, cutoff: float = 420.0) -> np.ndarray:
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    f = midi_to_hz(midi)
    sub = np.sin(2.0 * math.pi * f * t) * 0.72
    harm = (
        0.35 * np.sin(2.0 * math.pi * 2.0 * f * t)
        + 0.16 * np.sin(2.0 * math.pi * 3.0 * f * t)
    )
    sig = one_pole_lowpass(sub + harm, cutoff)
    attack = np.minimum(1.0, t / 0.008)
    release = np.minimum(1.0, np.maximum(0.0, (dur_s - t) / 0.04))
    env = attack * release * (0.45 + 0.55 * np.exp(-t * 3.5))
    mono = np.tanh(sig * env * 1.15) * 0.75
    return np.stack([mono, mono], axis=1)


def make_pad_chord(midis: list[float], dur_s: float, cutoff: float = 1600.0, fade_in: float = 0.25, fade_out: float = 0.35) -> np.ndarray:
    n = int(dur_s * SR)
    t = np.arange(n) / SR
    left = np.zeros(n, dtype=np.float64)
    right = np.zeros(n, dtype=np.float64)
    for idx, m in enumerate(midis):
        f = midi_to_hz(m)
        detune = 1.003 + 0.0012 * (idx % 3)
        l_osc = (
            0.55 * np.sin(2.0 * math.pi * f * t)
            + 0.25 * np.sin(2.0 * math.pi * (f * detune) * t + 0.4)
            + 0.14 * np.sin(2.0 * math.pi * (2.0 * f) * t)
        )
        r_osc = (
            0.55 * np.sin(2.0 * math.pi * (f / detune) * t + 0.7)
            + 0.25 * np.sin(2.0 * math.pi * f * t + 1.1)
            + 0.14 * np.sin(2.0 * math.pi * (2.0 * f * detune) * t)
        )
        left += l_osc
        right += r_osc
    norm = max(len(midis), 1) * 1.15
    stereo = np.stack([left / norm, right / norm], axis=1)
    stereo = one_pole_lowpass(stereo, cutoff)
    env = np.minimum(1.0, t / max(fade_in, 0.01)) * np.minimum(1.0, np.maximum(0.0, (dur_s - t) / max(fade_out, 0.01)))
    return stereo * env[:, None]


def synthesize_score() -> np.ndarray:
    rng = np.random.default_rng(42)
    buf = np.zeros((N_SAMPLES, 2), dtype=np.float64)

    # Eb minor / Gb major studio palette
    # MIDI: Eb2=39, B1=35, Db2=37, Gb2=42, Bb2=46, Eb3=51, F3=53, Gb3=54, Ab3=56, Bb3=58, Db4=61, Eb4=63, F4=65, Gb4=66, Bb4=70
    # ------------------------------------------------------------------
    # ACT 1 (0.0s .. 3.5s): Kinetic tension intro -> 1.75s Cobalt groove lock
    # ------------------------------------------------------------------
    add_at(buf, 0.0, make_pad_chord([51, 58, 63, 66], 3.5, cutoff=1200.0, fade_in=0.05, fade_out=0.25), 0.22)
    # Kinetic beat plucks on 0.0, 0.5, 1.0, 1.5
    for idx, bt in enumerate([0.0, 0.5, 1.0, 1.5]):
        add_at(buf, bt, make_pluck([63, 66, 70, 73][idx], 0.32, pan=(-0.3 if idx % 2 == 0 else 0.3)), 0.34)
        add_at(buf, bt, make_kick(0.18, punch=0.7), 0.45)

    # Post-aperture groove (1.75s .. 3.5s)
    for bt in [1.75, 2.25, 2.75, 3.25]:
        add_at(buf, bt, make_kick(0.24, punch=1.0), 0.72)
        add_at(buf, bt + 0.25, make_hat(0.055, bright=0.8, pan=0.25, rng=rng), 0.48)
    for bt in [2.25, 3.25]:
        add_at(buf, bt, make_snare(0.14, rng=rng), 0.36)
    for idx, bt in enumerate(np.arange(1.75, 3.50, 0.25)):
        note = [39, 39, 42, 39, 46, 42, 37][idx % 7]
        add_at(buf, float(bt), make_bass_note(note, 0.23, cutoff=520.0), 0.52)

    # ------------------------------------------------------------------
    # ACT 2 (3.5s .. 8.5s): Local Zero-Daemon minimal obsidian groove
    # ------------------------------------------------------------------
    add_at(buf, 3.5, make_pad_chord([51, 58, 63, 66], 2.5, cutoff=1150.0, fade_in=0.12, fade_out=0.20), 0.24)
    add_at(buf, 6.0, make_pad_chord([49, 56, 61, 65], 2.5, cutoff=1250.0, fade_in=0.15, fade_out=0.20), 0.24)

    arp_act2 = [63, 66, 70, 66, 61, 65, 68, 65]
    for step, bt in enumerate(np.arange(3.5, 8.5, 0.25)):
        bt_f = float(bt)
        if step % 2 == 0:
            add_at(buf, bt_f, make_kick(0.22, punch=0.95), 0.68)
        else:
            add_at(buf, bt_f, make_hat(0.05, bright=0.85, pan=(0.3 if step % 4 == 1 else -0.3), rng=rng), 0.44)
        if step % 4 == 2:
            add_at(buf, bt_f, make_snare(0.13, rng=rng), 0.34)
        bass_midi = 39 if bt_f < 6.0 else 37
        if step % 2 == 0:
            add_at(buf, bt_f, make_bass_note(bass_midi, 0.42, cutoff=460.0), 0.54)
        add_at(buf, bt_f, make_pluck(arp_act2[step % len(arp_act2)], 0.26, pan=(-0.35 if step % 2 == 0 else 0.35), warmth=2400.0), 0.22)

    # ------------------------------------------------------------------
    # ACT 3 (8.5s .. 14.0s): Deep Highland Emerald tailnet expansion
    # ------------------------------------------------------------------
    add_at(buf, 8.5, make_pad_chord([47, 54, 59, 63, 66], 2.0, cutoff=1750.0, fade_in=0.10, fade_out=0.20), 0.30)
    add_at(buf, 10.5, make_pad_chord([49, 56, 61, 65, 68], 1.75, cutoff=1850.0, fade_in=0.12, fade_out=0.20), 0.30)
    add_at(buf, 12.25, make_pad_chord([51, 58, 63, 66, 70], 1.75, cutoff=1950.0, fade_in=0.12, fade_out=0.15), 0.32)

    arp_act3 = [66, 70, 73, 70, 68, 70, 75, 70]
    for step, bt in enumerate(np.arange(8.5, 14.0, 0.25)):
        bt_f = float(bt)
        if step % 2 == 0:
            add_at(buf, bt_f, make_kick(0.24, punch=1.0), 0.72)
        else:
            add_at(buf, bt_f, make_hat(0.055, bright=0.9, pan=(0.35 if step % 4 == 1 else -0.35), rng=rng), 0.48)
        if step % 4 == 2:
            add_at(buf, bt_f, make_snare(0.15, rng=rng), 0.38)
        bass_midi = 35 if bt_f < 10.5 else (37 if bt_f < 12.25 else 39)
        if step % 2 == 0:
            add_at(buf, bt_f, make_bass_note(bass_midi, 0.44, cutoff=560.0), 0.58)
        add_at(buf, bt_f, make_pluck(arp_act3[step % len(arp_act3)], 0.30, pan=(-0.45 if step % 2 == 0 else 0.45), warmth=3200.0), 0.26)

    # ------------------------------------------------------------------
    # ACT 4 (14.0s .. 17.0s): Slam montage + Tension Tunnel + 125ms Vacuum
    # ------------------------------------------------------------------
    slam_times = [14.0, 14.7, 15.4]
    slam_chords = [[51, 58, 63], [54, 61, 66], [56, 63, 68]]
    for st, chord in zip(slam_times, slam_chords):
        add_at(buf, st, make_kick(0.26, punch=1.25), 0.85)
        add_at(buf, st, make_bass_note(chord[0] - 12, 0.55, cutoff=680.0), 0.65)
        add_at(buf, st, make_pad_chord(chord, 0.65, cutoff=2400.0, fade_in=0.01, fade_out=0.22), 0.36)
        add_at(buf, st + 0.35, make_snare(0.14, rng=rng), 0.42)

    # Tension tunnel accelerating riser (16.10s .. 16.875s)
    riser_dur = 0.775
    n_r = int(round(riser_dur * SR))
    tr = np.arange(n_r) / SR
    prog = tr / riser_dur
    # Rising pitch shimmer + filtered noise rush
    f_sweep = 155.56 * (2.0 ** (2.1 * (prog ** 1.7)))
    ph = 2.0 * math.pi * np.cumsum(f_sweep) / SR
    tone = (np.sin(ph) * 0.6 + np.sin(ph * 1.5) * 0.3) * (prog ** 1.4)
    rush = bandpass_fft(rng.standard_normal(n_r), 600.0, 9500.0) * (prog ** 2.0) * 0.38
    riser = np.stack([tone + rush, tone * 0.96 - rush * 0.9], axis=1) * 0.62
    add_at(buf, 16.10, riser, 1.0)
    # Rapid snare fill accelerating into vacuum
    for s_t in [16.10, 16.28, 16.44, 16.58, 16.69, 16.78]:
        add_at(buf, s_t, make_snare(0.08, rng=rng), 0.45)

    # ------------------------------------------------------------------
    # EXACT 125ms PURE VACUUM BREATH (16.875s .. 17.000s)
    # ------------------------------------------------------------------
    vac_fade0 = int(round(16.865 * SR))
    vac0 = int(round(16.875 * SR))
    vac1 = int(round(17.000 * SR))
    fade_len = vac0 - vac_fade0
    if fade_len > 0:
        buf[vac_fade0:vac0] *= np.linspace(1.0, 0.0, fade_len)[:, None]
    buf[vac0:vac1] = 0.0

    # ------------------------------------------------------------------
    # ACT 5 (17.0s .. 20.0s): Sub-drop Climax Finale (Eb major 9 resolve)
    # ------------------------------------------------------------------
    # Massive warm sub impact + soaring bright Ebmaj9 studio chord (Eb, G, Bb, D, F)
    add_at(buf, 17.00, make_kick(0.32, punch=1.3), 0.92)
    add_at(buf, 17.00, make_bass_note(39, 2.75, cutoff=480.0), 0.72)
    add_at(buf, 17.00, make_pad_chord([51, 55, 58, 62, 65, 70], 2.95, cutoff=3200.0, fade_in=0.02, fade_out=0.85), 0.50)
    # Shimmering crystalline top chord chime
    for idx, m in enumerate([75, 79, 82, 86]):
        add_at(buf, 17.00 + idx * 0.045, make_pluck(m, 1.4, pan=(-0.5 + idx * 0.33), warmth=5200.0), 0.22)
    # Final crisp heartbeat kick on 17.5, 18.0, 18.5
    for bt in [17.5, 18.0, 18.5]:
        add_at(buf, bt, make_kick(0.24, punch=0.85), 0.52)
        add_at(buf, bt + 0.25, make_hat(0.05, bright=0.75, pan=0.2, rng=rng), 0.32)

    # Gentle master tail fade-out on final 0.55s (19.45 .. 20.00s)
    tail0 = int(round(19.45 * SR))
    buf[tail0:] *= np.linspace(1.0, 0.0, N_SAMPLES - tail0)[:, None] ** 1.5

    # Soft master bus polish (preserve 125ms vacuum breath strictly at zero!)
    buf = np.tanh(buf * 0.92) * 0.90
    buf[vac0:vac1] = 0.0
    return buf


def synthesize_sfx() -> dict[str, np.ndarray]:
    rng = np.random.default_rng(108)
    out: dict[str, np.ndarray] = {}

    # 1. sub_drop.wav (0.75s): cinematic 95Hz -> 38Hz sub impact + crisp air punch
    n = int(0.75 * SR)
    t = np.arange(n) / SR
    f = 38.0 + 62.0 * np.exp(-t * 14.0)
    ph = 2.0 * math.pi * np.cumsum(f) / SR
    sub = np.sin(ph) * np.exp(-t * 4.2) * np.minimum(1.0, t / 0.004)
    punch = bandpass_fft(rng.standard_normal(n), 180.0, 2200.0) * np.exp(-t * 36.0) * 0.38
    mono = np.tanh((sub * 1.1 + punch) * 1.15) * 0.85
    out["sub_drop.wav"] = np.stack([mono, mono], axis=1)

    # 2. aperture_whoosh.wav (0.55s): silky stereo air sweep
    n = int(0.55 * SR)
    t = np.arange(n) / SR
    env = np.sin(math.pi * t / 0.55) ** 1.7
    noise_l = bandpass_fft(rng.standard_normal(n), 320.0, 4200.0)
    noise_r = bandpass_fft(rng.standard_normal(n), 420.0, 5000.0)
    shimmer = np.sin(2.0 * math.pi * (280.0 + 640.0 * (t / 0.55)) * t) * 0.14
    out["aperture_whoosh.wav"] = np.stack([(noise_l * 0.65 + shimmer) * env, (noise_r * 0.65 + shimmer) * env], axis=1) * 0.72

    # 3. whip_pan.wav (0.34s): tight directional left->right air swoosh
    n = int(0.34 * SR)
    t = np.arange(n) / SR
    env = np.sin(math.pi * t / 0.34) ** 1.4
    pan = -0.85 + 1.70 * (t / 0.34)
    noise = bandpass_fft(rng.standard_normal(n), 450.0, 6200.0)
    whoosh_tone = np.sin(2.0 * math.pi * (420.0 - 240.0 * (t / 0.34)) * t) * 0.20
    mono = (noise * 0.72 + whoosh_tone) * env
    l_g = np.cos((pan + 1.0) * math.pi * 0.25)
    r_g = np.sin((pan + 1.0) * math.pi * 0.25)
    out["whip_pan.wav"] = np.stack([mono * l_g, mono * r_g], axis=1) * 0.80

    # 4. riser_tension.wav (0.76s): rising glassy shimmer leading into vacuum breath
    n = int(0.76 * SR)
    t = np.arange(n) / SR
    p = t / 0.76
    f = 311.13 * (2.0 ** (1.8 * (p ** 1.8)))
    ph = 2.0 * math.pi * np.cumsum(f) / SR
    sig = (np.sin(ph) * 0.55 + np.sin(ph * 2.0) * 0.25) * (p ** 1.5)
    air = bandpass_fft(rng.standard_normal(n), 1500.0, 11000.0) * (p ** 2.2) * 0.35
    tail = np.minimum(1.0, np.maximum(0.0, (0.76 - t) / 0.012))
    out["riser_tension.wav"] = np.stack([(sig + air) * tail, (sig * 0.94 - air) * tail], axis=1) * 0.68

    # 5. accent_snap.wav (0.14s): ultra-crisp tactile slam snap
    n = int(0.14 * SR)
    t = np.arange(n) / SR
    click = np.sin(2.0 * math.pi * (1400.0 * np.exp(-t * 35.0)) * t) * np.exp(-t * 55.0)
    snap_n = bandpass_fft(rng.standard_normal(n), 1600.0, 10500.0) * np.exp(-t * 48.0) * 0.55
    mono = np.tanh((click * 0.75 + snap_n) * 1.25) * 0.75
    out["accent_snap.wav"] = np.stack([mono, mono], axis=1)

    # 6. packet_ping.wav (0.28s): clean crystalline two-tone network chime
    n = int(0.28 * SR)
    t = np.arange(n) / SR
    f1 = midi_to_hz(75)  # Eb5
    f2 = midi_to_hz(82)  # Bb5
    tone = (
        np.sin(2.0 * math.pi * f1 * t) * np.exp(-t * 16.0) * 0.55
        + np.sin(2.0 * math.pi * f2 * t) * np.exp(-np.maximum(0.0, t - 0.03) * 14.0) * (t >= 0.03) * 0.45
    ) * np.minimum(1.0, t / 0.003)
    out["packet_ping.wav"] = np.stack([tone * 0.72, tone * 0.68], axis=1)

    return out


def main() -> int:
    MEDIA_DIR.mkdir(parents=True, exist_ok=True)
    score = synthesize_score()
    score_path = MEDIA_DIR / "score_20s.wav"
    # Write raw first, then normalize carefully while keeping exact 125ms vacuum silence intact!
    write_wav_stereo(score_path, score, loudnorm_i=-14.5)

    # Re-enforce exact 125ms digital silence vacuum at 16.875s..17.000s after loudnorm
    with wave.open(str(score_path), "rb") as wf:
        raw = np.frombuffer(wf.readframes(wf.getnframes()), dtype=np.int16).reshape(-1, 2).copy()
    v0 = int(round(16.875 * SR))
    v1 = int(round(17.000 * SR))
    vf0 = int(round(16.867 * SR))
    if v1 <= len(raw):
        fade = np.linspace(1.0, 0.0, v0 - vf0)[:, None]
        raw[vf0:v0] = (raw[vf0:v0].astype(np.float64) * fade).astype(np.int16)
        raw[v0:v1] = 0
    with wave.open(str(score_path), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(raw.tobytes())

    sfx = synthesize_sfx()
    for name, arr in sfx.items():
        write_wav_stereo(MEDIA_DIR / name, arr, loudnorm_i=None)

    print(f"[soundtrack] Generated score_20s.wav + {len(sfx)} SFX in {MEDIA_DIR}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
