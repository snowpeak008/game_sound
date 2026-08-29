"""Creates a deliberately long-lived child for the Windows Job Object probe."""

from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import time


def run_grandchild() -> None:
    time.sleep(300)


def run_parent() -> None:
    print("READY", flush=True)
    if sys.stdin.readline().strip() != "GO":
        raise SystemExit(3)

    listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    _host, port = listener.getsockname()
    child = subprocess.Popen(
        [sys.executable, __file__, "--grandchild"],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    print(
        json.dumps(
            {"parent_pid": os.getpid(), "child_pid": child.pid, "listen_port": port},
            separators=(",", ":"),
        ),
        flush=True,
    )
    time.sleep(300)


if __name__ == "__main__":
    if sys.argv[1:] == ["--grandchild"]:
        run_grandchild()
    else:
        run_parent()
