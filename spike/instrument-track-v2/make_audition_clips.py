"""Create small, level-preserving A/B clips for review; not part of rendering."""

from __future__ import annotations

from array import array
import os
from pathlib import Path
import tempfile
import wave

from render_spike_v2 import read_wav_float


ROOT = Path(__file__).resolve().parent
V1 = ROOT.parent / "instrument-track"
OUTPUT = Path(tempfile.gettempdir()) / "timbre-instrument-track-v2-audition"
TARGET_RATE = 24_000
DURATION_SECONDS = 12


def convert(source: Path, target: Path) -> None:
    source_rate, channels, samples = read_wav_float(source)
    source_frames = len(samples) // channels
    target_frames = min(DURATION_SECONDS * TARGET_RATE, source_frames * TARGET_RATE // source_rate)
    pcm = array("h")
    for target_frame in range(target_frames):
        source_position = target_frame * source_rate / TARGET_RATE
        left_frame = int(source_position)
        right_frame = min(left_frame + 1, source_frames - 1)
        fraction = source_position - left_frame
        left = sum(samples[left_frame * channels + channel] for channel in range(channels)) / channels
        right = sum(samples[right_frame * channels + channel] for channel in range(channels)) / channels
        value = left + (right - left) * fraction
        pcm.append(round(max(-1.0, min(1.0, value)) * 32_767))
    target.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(os.fspath(target), "wb") as output:
        output.setnchannels(1)
        output.setsampwidth(2)
        output.setframerate(TARGET_RATE)
        output.writeframes(pcm.tobytes())


def main() -> None:
    sources = {
        "solo_v1_audition.wav": V1 / "solo.wav",
        "solo_v2_audition.wav": ROOT / "solo_v2.wav",
        "strong_v1_audition.wav": V1 / "strong.wav",
        "strong_v2_audition.wav": ROOT / "strong_v2.wav",
    }
    for name, source in sources.items():
        target = OUTPUT / name
        convert(source, target)
        print(f"READY\t{target.stat().st_size}\t{target}")


if __name__ == "__main__":
    main()

