from __future__ import annotations

import argparse
import ast
import hashlib
import json
import math
import re
import wave
from pathlib import Path
from typing import Any


CONTRACT = "timbre_system_sound_event_score_v1"
REPORT_CONTRACT = "timbre_system_sound_native_expansion_preflight_v1"
TOKEN = re.compile(r"^[a-z][a-z0-9_]{1,63}$")
FUNCTION_TOKEN = re.compile(r"^_?[a-z][a-z0-9_]{1,63}$")
SHA256 = re.compile(r"^[0-9a-f]{64}$")
TOPOLOGIES = {
    "single_continuous_action",
    "separated_mark_then_settle",
    "contact_then_latch",
    "continuous_state_transition",
    "request_then_acknowledgement",
}
SOURCE_KINDS = {
    "fm_operator_graph",
    "modal_resonator",
    "mass_spring_state",
    "filtered_noise_body",
    "impulse_excitation",
    "band_limited_harmonic",
}
SOURCE_ROLES = {"primary_causal_body", "subordinate_texture", "closure"}
ENTRY_BEHAVIORS = {"onset", "continuous_transfer", "subordinate_texture"}
ENERGY_RELATIONS = {
    "continuous_transfer",
    "independent_reexcitation",
    "settled_then_new_action",
}
CHANGE_DIMENSIONS = {
    "phase_count",
    "phase_topology",
    "source_mechanism",
    "energy_transfer",
    "material_motion",
}
SCORE_KEYS = {
    "contract",
    "theme_id",
    "event_id",
    "anchor_event_id",
    "engine_render_function",
    "engine_source_sha256",
    "phase_topology",
    "phases",
    "transitions",
    "declared_topology_change_dimensions",
    "frozen_noise_seed",
}
PHASE_KEYS = {
    "phase_id",
    "causal_role",
    "source_kind",
    "source_role",
    "entry_behavior",
    "material_motion",
    "state_model_id",
    "start_ms",
    "duration_ms",
    "noise_weight_milli",
    "render_functions",
}
TRANSITION_KEYS = {"from", "to", "energy_relation"}


class ScoreError(ValueError):
    pass


def _exact_keys(value: dict[str, Any], expected: set[str], label: str) -> None:
    actual = set(value)
    if actual != expected:
        missing = sorted(expected - actual)
        unknown = sorted(actual - expected)
        raise ScoreError(f"{label} fields mismatch; missing={missing}, unknown={unknown}")


def _token(value: Any, label: str) -> str:
    if not isinstance(value, str) or not TOKEN.fullmatch(value):
        raise ScoreError(f"{label} must be a canonical snake_case token")
    return value


def _function_token(value: Any, label: str) -> str:
    if not isinstance(value, str) or not FUNCTION_TOKEN.fullmatch(value):
        raise ScoreError(f"{label} must be a canonical Python function name")
    return value


def load_score(path: Path) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ScoreError(f"cannot read {path}: {error}") from error
    if not isinstance(value, dict):
        raise ScoreError("event score must be an object")
    validate_score(value)
    return value


def validate_score(score: dict[str, Any]) -> None:
    _exact_keys(score, SCORE_KEYS, "event score")
    if score["contract"] != CONTRACT:
        raise ScoreError(f"contract must equal {CONTRACT}")
    for field in ("theme_id", "event_id", "anchor_event_id"):
        _token(score[field], field)
    _function_token(score["engine_render_function"], "engine_render_function")
    if not isinstance(score["engine_source_sha256"], str) or not SHA256.fullmatch(
        score["engine_source_sha256"]
    ):
        raise ScoreError("engine_source_sha256 must be lowercase SHA-256")
    if score["phase_topology"] not in TOPOLOGIES:
        raise ScoreError("phase_topology is not canonical")
    phases = score["phases"]
    if not isinstance(phases, list) or not 1 <= len(phases) <= 3:
        raise ScoreError("phases must contain one to three entries")
    phase_ids: list[str] = []
    previous_start = -1
    has_noise = False
    for index, phase in enumerate(phases):
        if not isinstance(phase, dict):
            raise ScoreError(f"phases[{index}] must be an object")
        _exact_keys(phase, PHASE_KEYS, f"phases[{index}]")
        for field in ("phase_id", "causal_role", "material_motion"):
            _token(phase[field], f"phases[{index}].{field}")
        phase_id = phase["phase_id"]
        if phase_id in phase_ids:
            raise ScoreError("phase_id values must be unique")
        phase_ids.append(phase_id)
        if phase["source_kind"] not in SOURCE_KINDS:
            raise ScoreError(f"phases[{index}].source_kind is not canonical")
        if phase["source_role"] not in SOURCE_ROLES:
            raise ScoreError(f"phases[{index}].source_role is not canonical")
        if phase["entry_behavior"] not in ENTRY_BEHAVIORS:
            raise ScoreError(f"phases[{index}].entry_behavior is not canonical")
        if index == 0 and phase["entry_behavior"] != "onset":
            raise ScoreError("the first causal phase must enter with an onset")
        if phase["entry_behavior"] == "subordinate_texture" and phase["source_role"] != "subordinate_texture":
            raise ScoreError("subordinate_texture entry requires the subordinate source role")
        state_model = phase["state_model_id"]
        if state_model is not None:
            _token(state_model, f"phases[{index}].state_model_id")
        for field, minimum, maximum in (
            ("start_ms", 0, 5000),
            ("duration_ms", 1, 5000),
            ("noise_weight_milli", 0, 1000),
        ):
            value = phase[field]
            if isinstance(value, bool) or not isinstance(value, int) or not minimum <= value <= maximum:
                raise ScoreError(f"phases[{index}].{field} must be an integer in {minimum}..{maximum}")
        if phase["start_ms"] < previous_start:
            raise ScoreError("phases must be ordered by start_ms")
        previous_start = phase["start_ms"]
        functions = phase["render_functions"]
        if not isinstance(functions, list) or not functions or len(functions) != len(set(functions)):
            raise ScoreError(f"phases[{index}].render_functions must be a unique non-empty list")
        for function in functions:
            _function_token(function, f"phases[{index}].render_functions")
        has_noise = has_noise or phase["noise_weight_milli"] > 0

    transitions = score["transitions"]
    expected_transition_count = len(phases) - 1
    if not isinstance(transitions, list) or len(transitions) != expected_transition_count:
        raise ScoreError(f"transitions must contain exactly {expected_transition_count} entries")
    for index, transition in enumerate(transitions):
        if not isinstance(transition, dict):
            raise ScoreError(f"transitions[{index}] must be an object")
        _exact_keys(transition, TRANSITION_KEYS, f"transitions[{index}]")
        if transition["from"] != phase_ids[index] or transition["to"] != phase_ids[index + 1]:
            raise ScoreError("transitions must connect adjacent phases in order")
        if transition["energy_relation"] not in ENERGY_RELATIONS:
            raise ScoreError(f"transitions[{index}].energy_relation is not canonical")
        next_entry = phases[index + 1]["entry_behavior"]
        if (transition["energy_relation"] == "continuous_transfer") != (next_entry == "continuous_transfer"):
            raise ScoreError("continuous energy transfer and phase entry behavior do not agree")

    dimensions = score["declared_topology_change_dimensions"]
    if not isinstance(dimensions, list) or len(dimensions) != len(set(dimensions)):
        raise ScoreError("declared_topology_change_dimensions must be a unique list")
    if any(value not in CHANGE_DIMENSIONS for value in dimensions):
        raise ScoreError("declared_topology_change_dimensions contains a noncanonical value")
    seed = score["frozen_noise_seed"]
    if seed is not None and (isinstance(seed, bool) or not isinstance(seed, int) or not 0 <= seed <= 0xFFFFFFFF):
        raise ScoreError("frozen_noise_seed must be null or a uint32")
    if has_noise and seed is None:
        raise ScoreError("a score containing noise must freeze a deterministic seed")
    if not has_noise and seed is not None:
        raise ScoreError("frozen_noise_seed must be null when no phase declares noise")


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _contains_noise_reference(node: ast.AST) -> bool:
    return any(
        (isinstance(child, ast.Name) and child.id == "noise")
        or (
            isinstance(child, ast.Subscript)
            and isinstance(child.value, ast.Name)
            and child.value.id == "noise"
        )
        for child in ast.walk(node)
    )


def _numeric(node: ast.AST) -> float | None:
    if isinstance(node, ast.Constant) and isinstance(node.value, (int, float)) and not isinstance(node.value, bool):
        return float(node.value)
    return None


def _observed_noise_weight_milli(function: ast.FunctionDef) -> int:
    if not _contains_noise_reference(function):
        return 0
    coefficients: list[float] = []
    for node in ast.walk(function):
        if not isinstance(node, ast.BinOp) or not isinstance(node.op, ast.Mult):
            continue
        left = _numeric(node.left)
        right = _numeric(node.right)
        if left is not None and _contains_noise_reference(node.right):
            coefficients.append(abs(left))
        if right is not None and _contains_noise_reference(node.left):
            coefficients.append(abs(right))
    if not coefficients:
        return 1000
    return min(1000, round(max(coefficients) * 1000))


def audit_engine_source(score: dict[str, Any], engine_source: Path) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    errors: list[dict[str, Any]] = []
    actual_sha = _sha256(engine_source)
    if actual_sha != score["engine_source_sha256"]:
        errors.append(
            {
                "code": "engine_source_sha256_mismatch",
                "expected": score["engine_source_sha256"],
                "actual": actual_sha,
            }
        )
    try:
        tree = ast.parse(engine_source.read_text(encoding="utf-8"), filename=str(engine_source))
    except (OSError, SyntaxError) as error:
        return errors + [{"code": "engine_source_not_parseable", "detail": str(error)}], {}
    functions = {node.name: node for node in tree.body if isinstance(node, ast.FunctionDef)}
    render_name = score["engine_render_function"]
    if render_name not in functions:
        errors.append({"code": "engine_render_function_missing", "function": render_name})
        return errors, {"engine_source_sha256": actual_sha}

    assigned = {
        function
        for phase in score["phases"]
        for function in phase["render_functions"]
    }
    missing = sorted(assigned - set(functions))
    for function in missing:
        errors.append({"code": "phase_render_function_missing", "function": function})

    reachable: set[str] = set()
    pending = [render_name]
    while pending:
        current = pending.pop()
        node = functions[current]
        for call in ast.walk(node):
            if isinstance(call, ast.Call) and isinstance(call.func, ast.Name):
                target = call.func.id
                if target in functions and target not in reachable and target != render_name:
                    reachable.add(target)
                    pending.append(target)
    unassigned = sorted(reachable - assigned)
    unreachable = sorted(assigned - reachable)
    for function in unassigned:
        errors.append({"code": "reachable_engine_helper_not_assigned_to_phase", "function": function})
    for function in unreachable:
        errors.append({"code": "declared_phase_function_not_reachable", "function": function})

    observed: dict[str, int] = {}
    for function in sorted(assigned & set(functions)):
        observed[function] = _observed_noise_weight_milli(functions[function])
    for phase in score["phases"]:
        phase_observed = max((observed.get(name, 0) for name in phase["render_functions"]), default=0)
        if phase_observed != phase["noise_weight_milli"]:
            errors.append(
                {
                    "code": "phase_noise_weight_not_truthful",
                    "phase_id": phase["phase_id"],
                    "declared": phase["noise_weight_milli"],
                    "observed": phase_observed,
                }
            )
    return errors, {
        "engine_source_sha256": actual_sha,
        "reachable_local_helpers": sorted(reachable),
        "declared_phase_helpers": sorted(assigned),
        "observed_noise_weight_milli_by_helper": observed,
    }


def _dimension_value(score: dict[str, Any], dimension: str) -> Any:
    if dimension == "phase_count":
        return len(score["phases"])
    if dimension == "phase_topology":
        return score["phase_topology"]
    if dimension == "source_mechanism":
        return [phase["source_kind"] for phase in score["phases"]]
    if dimension == "energy_transfer":
        return [transition["energy_relation"] for transition in score["transitions"]]
    if dimension == "material_motion":
        return [phase["material_motion"] for phase in score["phases"]]
    raise AssertionError(dimension)


def compare_scores(anchor: dict[str, Any], candidate: dict[str, Any]) -> tuple[list[dict[str, Any]], dict[str, bool]]:
    errors: list[dict[str, Any]] = []
    if anchor["theme_id"] != candidate["theme_id"]:
        errors.append({"code": "anchor_theme_mismatch"})
    if candidate["anchor_event_id"] != anchor["event_id"]:
        errors.append({"code": "anchor_event_binding_mismatch"})
    actual_changes = {
        dimension: _dimension_value(anchor, dimension) != _dimension_value(candidate, dimension)
        for dimension in sorted(CHANGE_DIMENSIONS)
    }
    declared = set(candidate["declared_topology_change_dimensions"])
    if not declared:
        errors.append({"code": "candidate_declares_no_topology_change"})
    false_claims = sorted(dimension for dimension in declared if not actual_changes[dimension])
    omitted = sorted(dimension for dimension, changed in actual_changes.items() if changed and dimension not in declared)
    if false_claims:
        errors.append({"code": "declared_topology_change_not_real", "dimensions": false_claims})
    if omitted:
        errors.append({"code": "actual_topology_change_not_declared", "dimensions": omitted})
    if not any(actual_changes.values()):
        errors.append({"code": "candidate_reuses_anchor_audible_topology"})
    return errors, actual_changes


def architecture_errors(score: dict[str, Any]) -> list[dict[str, Any]]:
    errors: list[dict[str, Any]] = []
    for phase in score["phases"]:
        if (
            phase["source_role"] == "primary_causal_body"
            and phase["duration_ms"] > 40
            and phase["noise_weight_milli"] > 350
        ):
            errors.append(
                {
                    "code": "sustained_primary_causal_body_uses_noise",
                    "phase_id": phase["phase_id"],
                    "noise_weight_milli": phase["noise_weight_milli"],
                }
            )
        if phase["source_kind"] == "filtered_noise_body" and phase["source_role"] != "subordinate_texture":
            errors.append({"code": "filtered_noise_masquerades_as_material", "phase_id": phase["phase_id"]})
    if score["phase_topology"] == "continuous_state_transition":
        state_models = {phase["state_model_id"] for phase in score["phases"]}
        continuous = all(
            transition["energy_relation"] == "continuous_transfer"
            for transition in score["transitions"]
        )
        if None in state_models or len(state_models) != 1 or not continuous:
            errors.append({"code": "mechanical_energy_disconnected"})
    return errors


def read_pcm24_diagnostics(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as wav:
        channels = wav.getnchannels()
        sample_width = wav.getsampwidth()
        sample_rate = wav.getframerate()
        frames = wav.getnframes()
        compression = wav.getcomptype()
        raw = wav.readframes(frames)
    if channels != 2 or sample_width != 3 or sample_rate != 48_000 or compression != "NONE":
        raise ValueError("WAV must be uncompressed stereo PCM24 at 48 kHz")
    values: list[float] = []
    stride = channels * sample_width
    for offset in range(0, len(raw), stride):
        mixed = 0.0
        for channel in range(channels):
            start = offset + channel * sample_width
            integer = int.from_bytes(raw[start : start + 3], "little", signed=False)
            if integer & 0x800000:
                integer -= 1 << 24
            mixed += integer / 8_388_608.0
        values.append(mixed / channels)
    window = 240
    envelope = [
        math.sqrt(sum(sample * sample for sample in values[index : index + window]) / window)
        for index in range(0, max(0, len(values) - window + 1), window)
    ]
    peak = max(envelope, default=0.0)
    threshold = peak * 0.18
    onsets: list[int] = []
    active = False
    last_onset_ms = -10_000
    for index, value in enumerate(envelope):
        time_ms = index * 5
        now_active = value >= threshold and peak > 0
        if now_active and not active and time_ms - last_onset_ms >= 45:
            onsets.append(time_ms)
            last_onset_ms = time_ms
        active = now_active
    return {
        "sha256": _sha256(path),
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_width_bits": sample_width * 8,
        "duration_ms": round(frames / sample_rate * 1000),
        "detected_onset_times_ms": onsets,
    }


def audio_topology(anchor: dict[str, Any], candidate: dict[str, Any]) -> dict[str, Any]:
    def normalized(value: dict[str, Any]) -> list[float]:
        duration = max(1, value["duration_ms"])
        return [round(onset / duration, 6) for onset in value["detected_onset_times_ms"]]

    anchor_normalized = normalized(anchor)
    candidate_normalized = normalized(candidate)
    same_count = len(anchor_normalized) == len(candidate_normalized)
    maximum_delta = None
    if same_count and anchor_normalized:
        maximum_delta = round(
            max(abs(first - second) for first, second in zip(anchor_normalized, candidate_normalized, strict=True)),
            6,
        )
    return {
        "anchor_normalized_onsets": anchor_normalized,
        "candidate_normalized_onsets": candidate_normalized,
        "same_onset_count": same_count,
        "maximum_normalized_onset_delta": maximum_delta,
        "near_same_onset_topology": bool(same_count and maximum_delta is not None and maximum_delta <= 0.06),
    }


def preflight(
    anchor_score_path: Path,
    candidate_score_path: Path,
    anchor_wav: Path,
    candidate_wav: Path,
    engine_source: Path,
) -> dict[str, Any]:
    errors: list[dict[str, Any]] = []
    diagnostics: dict[str, Any] = {}
    try:
        anchor_score = load_score(anchor_score_path)
        candidate_score = load_score(candidate_score_path)
    except ScoreError as error:
        return {
            "contract": REPORT_CONTRACT,
            "passed": False,
            "errors": [{"code": "event_score_invalid", "detail": str(error)}],
            "diagnostics": {},
        }
    comparison_errors, actual_changes = compare_scores(anchor_score, candidate_score)
    errors.extend(comparison_errors)
    errors.extend(architecture_errors(candidate_score))
    source_errors, source_diagnostics = audit_engine_source(candidate_score, engine_source)
    errors.extend(source_errors)
    diagnostics["actual_topology_changes"] = actual_changes
    diagnostics["engine_source"] = source_diagnostics
    try:
        anchor_audio = read_pcm24_diagnostics(anchor_wav)
        candidate_audio = read_pcm24_diagnostics(candidate_wav)
        diagnostics["anchor_audio"] = anchor_audio
        diagnostics["candidate_audio"] = candidate_audio
        diagnostics["audio_topology"] = audio_topology(anchor_audio, candidate_audio)
    except (OSError, EOFError, wave.Error, ValueError) as error:
        errors.append({"code": "audio_contract_invalid", "detail": str(error)})
    return {
        "contract": REPORT_CONTRACT,
        "theme_id": candidate_score["theme_id"],
        "anchor_event_id": anchor_score["event_id"],
        "candidate_event_id": candidate_score["event_id"],
        "passed": not errors,
        "errors": errors,
        "diagnostics": diagnostics,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Fail-closed preflight for a theme-native system-sound expansion.")
    parser.add_argument("--anchor-score", type=Path, required=True)
    parser.add_argument("--candidate-score", type=Path, required=True)
    parser.add_argument("--anchor-wav", type=Path, required=True)
    parser.add_argument("--candidate-wav", type=Path, required=True)
    parser.add_argument("--engine-source", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    report = preflight(
        args.anchor_score.resolve(),
        args.candidate_score.resolve(),
        args.anchor_wav.resolve(),
        args.candidate_wav.resolve(),
        args.engine_source.resolve(),
    )
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": report["passed"], "error_codes": [item["code"] for item in report["errors"]]}, ensure_ascii=False))
    return 0 if report["passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
