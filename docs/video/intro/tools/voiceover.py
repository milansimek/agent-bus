#!/usr/bin/env python3
"""Generate normalized studio voiceover WAV clips via local Qwen3-TTS.

Writes `vo_1.wav` .. `vo_4.wav` (48 kHz mono PCM, loudnorm -16 LUFS) into `../media/`.
Falls back cleanly with exit code 0 if the local TTS server is not running.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

TTS_URL = os.environ.get("QWEN_TTS_URL", "http://127.0.0.1:8789/v1/audio/speech")
VOICE = os.environ.get("QWEN_TTS_VOICE", "uk_london_male")
MEDIA_DIR = Path(__file__).resolve().parent.parent / "media"

LINES: list[tuple[str, str, float]] = [
    (
        "vo_1.wav",
        "Stop copy-pasting between coding agents. Meet Agent Bus.",
        3.28,
    ),
    (
        "vo_2.wav",
        "Locally, it runs with zero daemon... waking idle sessions on inotify in milliseconds.",
        4.68,
    ),
    (
        "vo_3.wav",
        "Need multiple machines? Run one tiny server on your tailnet... and every agent connects across hosts automatically.",
        5.16,
    ),
    (
        "vo_4.wav",
        "One binary, zero polling. Install Agent Bus in one line.",
        2.84,
    ),
]


def probe_duration(path: Path) -> float:
    out = subprocess.check_output(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            str(path),
        ],
        text=True,
    ).strip()
    return float(out)


def synthesize_line(text: str, out_wav: Path, max_dur: float) -> bool:
    payload = json.dumps(
        {
            "model": "qwen3-tts",
            "voice": VOICE,
            "input": text,
            "response_format": "wav",
            "pause_preset": "studio",
        }
    ).encode("utf-8")

    req = urllib.request.Request(
        TTS_URL,
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw_audio = resp.read()
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        print(f"[voiceover] TTS unreachable at {TTS_URL}: {exc}", file=sys.stderr)
        return False

    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as tmp:
        tmp.write(raw_audio)
        raw_path = Path(tmp.name)

    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as tmp2:
        trimmed_path = Path(tmp2.name)

    try:
        # Pass 1: Trim ONLY leading & trailing silence (never internal pauses), high-pass at 75Hz
        trim_af = (
            "highpass=f=75,"
            "silenceremove=start_periods=1:start_duration=0.02:start_threshold=-45dB,"
            "areverse,"
            "silenceremove=start_periods=1:start_duration=0.02:start_threshold=-45dB,"
            "areverse"
        )
        subprocess.run(
            [
                "ffmpeg",
                "-nostdin",
                "-y",
                "-v",
                "error",
                "-i",
                str(raw_path),
                "-af",
                trim_af,
                "-ar",
                "48000",
                "-ac",
                "1",
                "-c:a",
                "pcm_s16le",
                str(trimmed_path),
            ],
            check=True,
        )

        # Pass 2: Gently fit to Act budget if needed, then loudnorm to -16 LUFS
        dur = probe_duration(trimmed_path)
        filters: list[str] = []
        if dur > max_dur:
            tempo = min(1.28, dur / max_dur)
            filters.append(f"atempo={tempo:.4f}")
        filters.append("loudnorm=I=-16:TP=-1.5:LRA=7")
        subprocess.run(
            [
                "ffmpeg",
                "-nostdin",
                "-y",
                "-v",
                "error",
                "-i",
                str(trimmed_path),
                "-af",
                ",".join(filters),
                "-ar",
                "48000",
                "-ac",
                "1",
                "-c:a",
                "pcm_s16le",
                str(out_wav),
            ],
            check=True,
        )
    finally:
        raw_path.unlink(missing_ok=True)
        trimmed_path.unlink(missing_ok=True)
    return True


def main() -> int:
    MEDIA_DIR.mkdir(parents=True, exist_ok=True)
    durations: dict[str, float] = {}

    for filename, text, max_dur in LINES:
        out_path = MEDIA_DIR / filename
        if not synthesize_line(text, out_path, max_dur):
            print("[voiceover] Skipping voiceover synthesis (instrumental fallback).")
            return 0
        dur = probe_duration(out_path)
        durations[filename] = round(dur, 3)
        print(f"[voiceover] {filename}: {dur:.3f}s (budget <= {max_dur:.2f}s) — {text}")

    print("[voiceover] Summary:", json.dumps(durations))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
