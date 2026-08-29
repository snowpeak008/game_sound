"""Build a browser-compatible PCM16 audition copy from a PCM24 WAV."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import wave


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()

    source = args.source.resolve(strict=True)
    output = args.output.resolve()
    if output.exists():
        raise FileExistsError(f"refusing to overwrite audition copy: {output}")
    if output.parent != source.parent:
        raise ValueError("audition copy must remain beside its source WAV")

    with wave.open(str(source), "rb") as reader:
        channels = reader.getnchannels()
        sample_rate_hz = reader.getframerate()
        sample_width_bytes = reader.getsampwidth()
        frames = reader.getnframes()
        compression = reader.getcomptype()
        pcm24 = reader.readframes(frames)

    if channels not in (1, 2):
        raise ValueError(f"unsupported channel count: {channels}")
    if sample_width_bytes != 3:
        raise ValueError(f"source must be PCM24, got {sample_width_bytes * 8} bits")
    if compression != "NONE":
        raise ValueError(f"source must be uncompressed PCM, got {compression}")
    expected_bytes = frames * channels * sample_width_bytes
    if len(pcm24) != expected_bytes:
        raise ValueError(f"truncated PCM payload: {len(pcm24)} != {expected_bytes}")

    pcm16 = bytearray(frames * channels * 2)
    output_offset = 0
    for input_offset in range(0, len(pcm24), 3):
        sample = (
            pcm24[input_offset]
            | (pcm24[input_offset + 1] << 8)
            | (pcm24[input_offset + 2] << 16)
        )
        if sample & 0x800000:
            sample -= 1 << 24
        pcm16[output_offset : output_offset + 2] = (sample >> 8).to_bytes(
            2, "little", signed=True
        )
        output_offset += 2

    with wave.open(str(output), "wb") as writer:
        writer.setnchannels(channels)
        writer.setsampwidth(2)
        writer.setframerate(sample_rate_hz)
        writer.writeframes(pcm16)

    print(
        json.dumps(
            {
                "algorithm": "signed_pcm24le_arithmetic_shift_right_8_to_pcm16le_v1",
                "channels": channels,
                "frames": frames,
                "output": str(output),
                "outputSha256": sha256_file(output),
                "sampleRateHz": sample_rate_hz,
                "source": str(source),
                "sourceSha256": sha256_file(source),
            },
            sort_keys=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
