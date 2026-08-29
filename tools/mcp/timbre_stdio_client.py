#!/usr/bin/env python3
"""Minimal dependency-free controller example for Timbre's stdio MCP server."""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path
from typing import Any, TextIO


class TimbreMcpClient:
    def __init__(
        self,
        server: Path,
        output_root: Path,
        data_directory: Path | None = None,
    ) -> None:
        environment = os.environ.copy()
        environment["TIMBRE_CONTROLLER_OUTPUT_ROOT"] = str(output_root.resolve())
        if data_directory is not None:
            environment["TIMBRE_DATA_DIRECTORY"] = str(data_directory.resolve())
        creation_flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        self._stderr_lines: list[str] = []
        self._process = subprocess.Popen(
            [str(server.resolve())],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
            env=environment,
            creationflags=creation_flags,
        )
        if self._process.stdin is None or self._process.stdout is None:
            raise RuntimeError("failed to open Timbre MCP stdio pipes")
        self._stdin: TextIO = self._process.stdin
        self._stdout: TextIO = self._process.stdout
        if self._process.stderr is not None:
            threading.Thread(
                target=self._drain_stderr,
                args=(self._process.stderr,),
                daemon=True,
            ).start()
        self._next_id = 1
        self._request(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "clientInfo": {"name": "timbre-stdio-example", "version": "1.0"},
            },
        )
        self._notify("notifications/initialized", {})

    def close(self) -> None:
        if self._process.poll() is None:
            self._process.terminate()
            try:
                self._process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self._process.kill()
                self._process.wait(timeout=5)

    def call_tool(self, name: str, arguments: dict[str, Any]) -> dict[str, Any]:
        response = self._request("tools/call", {"name": name, "arguments": arguments})
        result = response.get("result", {})
        structured = result.get("structuredContent")
        if not isinstance(structured, dict):
            content = result.get("content", [])
            if not content or not isinstance(content[0].get("text"), str):
                raise RuntimeError(f"invalid Timbre tool response: {response}")
            structured = json.loads(content[0]["text"])
        if result.get("isError"):
            raise RuntimeError(
                f"{structured.get('code', 'TIMBRE_TOOL_ERROR')}: "
                f"{structured.get('message', 'unknown Timbre tool error')}"
            )
        return structured

    def wait_for_job(self, job_id: str, timeout_seconds: float) -> dict[str, Any]:
        deadline = time.monotonic() + timeout_seconds
        while True:
            state = self.call_tool("get_job", {"jobId": job_id})
            if state.get("status") in {"succeeded", "failed", "cancelled"}:
                return state
            if time.monotonic() >= deadline:
                self.call_tool("cancel_job", {"jobId": job_id})
                raise TimeoutError(f"Timbre job timed out: {job_id}")
            time.sleep(1.0)

    def _request(self, method: str, params: dict[str, Any]) -> dict[str, Any]:
        request_id = self._next_id
        self._next_id += 1
        self._write(
            {
                "jsonrpc": "2.0",
                "id": request_id,
                "method": method,
                "params": params,
            }
        )
        line = self._stdout.readline()
        if not line:
            details = "".join(self._stderr_lines[-20:]).strip()
            raise RuntimeError(
                f"Timbre MCP server exited before responding"
                + (f": {details}" if details else "")
            )
        response = json.loads(line)
        if response.get("id") != request_id:
            raise RuntimeError(f"unexpected Timbre response id: {response}")
        if "error" in response:
            raise RuntimeError(f"Timbre MCP protocol error: {response['error']}")
        return response

    def _notify(self, method: str, params: dict[str, Any]) -> None:
        self._write({"jsonrpc": "2.0", "method": method, "params": params})

    def _write(self, frame: dict[str, Any]) -> None:
        self._stdin.write(json.dumps(frame, ensure_ascii=False, separators=(",", ":")))
        self._stdin.write("\n")
        self._stdin.flush()

    def _drain_stderr(self, stream: TextIO) -> None:
        for line in stream:
            self._stderr_lines.append(line)


def parse_arguments() -> argparse.Namespace:
    repository_root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--server",
        type=Path,
        default=repository_root / "target" / "release" / "timbre-mcp-server.exe",
    )
    parser.add_argument("--output-root", type=Path, required=True)
    parser.add_argument("--data-directory", type=Path)
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--relative-path", default="audio/background/generated.wav")
    parser.add_argument("--duration-seconds", type=float, default=60.0)
    parser.add_argument("--request-id", default=f"example-{uuid.uuid4().hex}")
    parser.add_argument("--workflow-id", default="stdio-example")
    parser.add_argument("--expert", action="store_true")
    parser.add_argument("--provider-id")
    parser.add_argument("--timeout-seconds", type=float, default=1800.0)
    return parser.parse_args()


def main() -> int:
    arguments = parse_arguments()
    if not arguments.server.is_file():
        raise FileNotFoundError(
            f"MCP server is missing; build it first: {arguments.server}"
        )
    arguments.output_root.mkdir(parents=True, exist_ok=True)
    client = TimbreMcpClient(
        arguments.server,
        arguments.output_root,
        arguments.data_directory,
    )
    try:
        delivery = {
            "rootId": "controller",
            "relativePath": arguments.relative_path,
            "conflictPolicy": "fail",
        }
        if arguments.expert:
            payload: dict[str, Any] = {
                "requestId": arguments.request_id,
                "workflowId": arguments.workflow_id,
                "userText": arguments.prompt,
                "durationSeconds": arguments.duration_seconds,
                "delivery": delivery,
            }
            if arguments.provider_id:
                payload["providerId"] = arguments.provider_id
            queued = client.call_tool("submit_expert_music_job", payload)
        else:
            queued = client.call_tool(
                "submit_music_job",
                {
                    "requestId": arguments.request_id,
                    "workflowId": arguments.workflow_id,
                    "params": {
                        "prompt": arguments.prompt,
                        "instrumental": True,
                        "durationSeconds": arguments.duration_seconds,
                    },
                    "delivery": delivery,
                },
            )
        state = client.wait_for_job(queued["jobId"], arguments.timeout_seconds)
        print(json.dumps(state, ensure_ascii=False, indent=2))
        return 0 if state.get("status") == "succeeded" else 1
    finally:
        client.close()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (FileNotFoundError, RuntimeError, TimeoutError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        raise SystemExit(1) from error
