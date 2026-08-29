"""List or extract selected members from a remote ZIP using HTTP byte ranges.

This keeps the Virtual Playing Orchestra spike small: Archive.org publishes one
616 MB ZIP and supports standard HTTP Range requests, so the probe downloads
only the cello members named by the selected SFZ programs.
"""

from __future__ import annotations

import argparse
import binascii
import concurrent.futures
import pathlib
import re
import struct
import urllib.request
import zlib


USER_AGENT = "Timbre-instrument-track-spike/2"
EOCD_SIGNATURE = b"PK\x05\x06"
CENTRAL_SIGNATURE = b"PK\x01\x02"
LOCAL_SIGNATURE = b"PK\x03\x04"


def request_bytes(url: str, start: int, end: int) -> bytes:
    request = urllib.request.Request(
        url,
        headers={"Range": f"bytes={start}-{end}", "User-Agent": USER_AGENT},
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        if response.status != 206:
            raise RuntimeError(f"Range request returned HTTP {response.status}")
        return response.read()


def remote_size(url: str) -> int:
    request = urllib.request.Request(url, method="HEAD", headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:
        if response.headers.get("Accept-Ranges", "").lower() != "bytes":
            raise RuntimeError("Remote server does not advertise byte ranges")
        value = response.headers.get("Content-Length")
        if not value:
            raise RuntimeError("Remote server did not provide Content-Length")
        return int(value)


def central_entries(url: str) -> list[dict[str, int | str]]:
    size = remote_size(url)
    tail_start = max(0, size - 65_557)
    tail = request_bytes(url, tail_start, size - 1)
    position = tail.rfind(EOCD_SIGNATURE)
    if position < 0:
        raise RuntimeError("ZIP end-of-central-directory record was not found")
    eocd = struct.unpack_from("<4s4H2IH", tail, position)
    _, disk_number, cd_disk, disk_entries, total_entries, cd_size, cd_offset, _ = eocd
    if disk_number or cd_disk or disk_entries != total_entries:
        raise RuntimeError("Multi-disk ZIP archives are not supported")
    if cd_size == 0xFFFFFFFF or cd_offset == 0xFFFFFFFF:
        raise RuntimeError("ZIP64 archives are not supported by this probe helper")

    directory = request_bytes(url, cd_offset, cd_offset + cd_size - 1)
    entries: list[dict[str, int | str]] = []
    cursor = 0
    for _ in range(total_entries):
        fields = struct.unpack_from("<4s6H3I5H2I", directory, cursor)
        if fields[0] != CENTRAL_SIGNATURE:
            raise RuntimeError(f"Invalid central directory signature at {cursor}")
        (
            _,
            _,
            _,
            flags,
            compression,
            _,
            _,
            crc32,
            compressed_size,
            uncompressed_size,
            filename_length,
            extra_length,
            comment_length,
            _,
            _,
            _,
            local_offset,
        ) = fields
        name_start = cursor + 46
        raw_name = directory[name_start : name_start + filename_length]
        encoding = "utf-8" if flags & 0x800 else "cp437"
        name = raw_name.decode(encoding)
        entries.append(
            {
                "name": name,
                "flags": flags,
                "compression": compression,
                "crc32": crc32,
                "compressed_size": compressed_size,
                "uncompressed_size": uncompressed_size,
                "local_offset": local_offset,
            }
        )
        cursor = name_start + filename_length + extra_length + comment_length
    return entries


def extract_entry(url: str, entry: dict[str, int | str], output_root: pathlib.Path) -> pathlib.Path:
    name = str(entry["name"])
    relative = pathlib.PurePosixPath(name)
    if relative.is_absolute() or ".." in relative.parts:
        raise RuntimeError(f"Unsafe ZIP member path: {name}")
    output_path = output_root.joinpath(*relative.parts)
    if name.endswith("/"):
        output_path.mkdir(parents=True, exist_ok=True)
        return output_path

    if output_path.is_file() and output_path.stat().st_size == int(entry["uncompressed_size"]):
        existing = output_path.read_bytes()
        if binascii.crc32(existing) & 0xFFFFFFFF == int(entry["crc32"]):
            return output_path

    offset = int(entry["local_offset"])
    header = request_bytes(url, offset, offset + 29)
    fields = struct.unpack("<4s5H3I2H", header)
    if fields[0] != LOCAL_SIGNATURE:
        raise RuntimeError(f"Invalid local header for {name}")
    filename_length, extra_length = fields[-2:]
    data_start = offset + 30 + filename_length + extra_length
    compressed_size = int(entry["compressed_size"])
    payload = request_bytes(url, data_start, data_start + compressed_size - 1)
    compression = int(entry["compression"])
    if compression == 0:
        decoded = payload
    elif compression == 8:
        decoded = zlib.decompress(payload, -zlib.MAX_WBITS)
    else:
        raise RuntimeError(f"Unsupported ZIP compression {compression} for {name}")
    if len(decoded) != int(entry["uncompressed_size"]):
        raise RuntimeError(f"Uncompressed size mismatch for {name}")
    if binascii.crc32(decoded) & 0xFFFFFFFF != int(entry["crc32"]):
        raise RuntimeError(f"CRC mismatch for {name}")
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_bytes(decoded)
    return output_path


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("--match", action="append", default=[])
    parser.add_argument("--output")
    parser.add_argument("--workers", type=int, default=8)
    args = parser.parse_args()
    patterns = [re.compile(value, re.IGNORECASE) for value in args.match]
    entries = central_entries(args.url)
    selected = [
        entry
        for entry in entries
        if not patterns or any(pattern.search(str(entry["name"])) for pattern in patterns)
    ]
    if args.output:
        output_root = pathlib.Path(args.output).resolve()
        files = [entry for entry in selected if not str(entry["name"]).endswith("/")]
        directories = [entry for entry in selected if str(entry["name"]).endswith("/")]
        for entry in directories:
            extract_entry(args.url, entry, output_root)
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as executor:
            futures = {
                executor.submit(extract_entry, args.url, entry, output_root): entry
                for entry in files
            }
            for future in concurrent.futures.as_completed(futures):
                entry = futures[future]
                path = future.result()
                print(f"READY\t{entry['uncompressed_size']}\t{path}", flush=True)
    else:
        for entry in selected:
            print(
                f"{entry['uncompressed_size']}\t{entry['compressed_size']}\t{entry['name']}"
            )


if __name__ == "__main__":
    main()
