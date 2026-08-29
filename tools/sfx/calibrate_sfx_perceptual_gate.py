#!/usr/bin/env python3
"""Offline Batch 6C perceptual-gate calibration over the frozen Batch 6B review set."""

from __future__ import annotations

import argparse
import gc
import hashlib
import json
import os
from pathlib import Path
import sys
from typing import Any

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")

CLAP_REVISION = "8fa0f1c6d0433df6e97c127f64b2a1d6c0dcda8a"
CLAP_WEIGHT_SHA256 = "1cd3c601bc4afe0fa87be3de4c13dd2cfadd249fac1e29acf74a9b296c3219bb"
AES_REVISION = "9b1dd8e5df9af7216e836a98974fe3b82c56ded6"
AES_WEIGHT_SHA256 = "a5a3c2412649cc2384ec525ffd5180ce6c4778f43bed6108e0a1303de04d014e"
EVALUATOR_PROFILE = "sfx-perceptual-gate-calibration-v1"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--prompt-manifest", type=Path, required=True)
    parser.add_argument("--answer-key", type=Path, required=True)
    parser.add_argument("--human-review", type=Path, required=True)
    parser.add_argument("--generation-manifest", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--clap-root", type=Path, required=True)
    parser.add_argument("--audiobox-root", type=Path, required=True)
    parser.add_argument("--python-packages", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def build_rows(args: argparse.Namespace) -> list[dict[str, Any]]:
    prompt_manifest = load_json(args.prompt_manifest)
    answer_key = load_json(args.answer_key)
    review = load_json(args.human_review)
    generation = load_json(args.generation_manifest)

    scenario_by_id = {item["scenario_id"]: item for item in prompt_manifest["scenarios"]}
    decision_by_pair = {item["pair_id"]: item for item in review["decisions"]}
    generation_by_trial = {item["trial_id"]: item for item in generation["items"]}
    require(len(scenario_by_id) == 8, "prompt manifest must contain eight scenarios")
    require(len(decision_by_pair) == 24, "human review must contain 24 decisions")
    require(len(generation_by_trial) == 48, "generation manifest must contain 48 trials")

    rows: list[dict[str, Any]] = []
    for pair in answer_key["pairs"]:
        decision = decision_by_pair[pair["pair_id"]]
        scenario = scenario_by_id[pair["scenario_id"]]
        candidates = scenario["candidates"]
        evaluation_caption = candidates[0]["evaluation_positive_caption"]
        confusers = candidates[0]["confuser_captions"]
        require(
            all(item["evaluation_positive_caption"] == evaluation_caption for item in candidates),
            "evaluation caption must not depend on generation profile",
        )
        require(
            all(item["confuser_captions"] == confusers for item in candidates),
            "confusers must not depend on generation profile",
        )
        for variant in pair["variants"]:
            suffix = variant["label"].lower()
            target_score = decision[f"target_match_{suffix}_1_to_5"]
            quality_score = decision[f"audio_quality_{suffix}_1_to_5"]
            artifact = decision[f"unwanted_artifact_{suffix}"]
            human_usable = target_score >= 4 and quality_score >= 4 and not artifact
            trial_id = variant["trial_id"]
            generation_item = generation_by_trial[trial_id]
            audio_path = args.audio_root / generation_item["mastered"]["path"]
            require(audio_path.is_file(), f"missing audio for {trial_id}")
            actual_sha = sha256_file(audio_path)
            require(actual_sha == variant["generation_artifact_sha256"], f"audio hash drift for {trial_id}")
            rows.append(
                {
                    "trial_id": trial_id,
                    "pair_id": pair["pair_id"],
                    "scenario_id": pair["scenario_id"],
                    "category": scenario["category"],
                    "prompt_strategy": variant["prompt_strategy"],
                    "seed": variant["seed"],
                    "artifact_sha256": actual_sha,
                    "audio_path": str(audio_path.resolve()),
                    "evaluation_positive_caption": evaluation_caption,
                    "confuser_captions": confusers,
                    "human_target_score": target_score,
                    "human_quality_score": quality_score,
                    "human_unwanted_artifact": artifact,
                    "human_usable": human_usable,
                    "signal_qa_passed": generation_item["technical_passed"],
                }
            )
    rows.sort(key=lambda item: int(item["trial_id"].rsplit("-", 1)[1]))
    require(len(rows) == 48, "calibration rows must contain 48 trials")
    require(sum(item["human_usable"] for item in rows) == 6, "calibration labels must contain 6 positives")
    return rows


def evaluate_clap(rows: list[dict[str, Any]], model_root: Path) -> None:
    import torch
    import torch.nn.functional as functional
    import torchaudio
    from transformers import ClapModel, ClapProcessor

    processor = ClapProcessor.from_pretrained(model_root, local_files_only=True)
    model = ClapModel.from_pretrained(model_root, local_files_only=True).eval()
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    model.to(device)

    texts: list[str] = []
    text_index: dict[str, int] = {}
    for row in rows:
        for value in [row["evaluation_positive_caption"], *row["confuser_captions"]]:
            if value not in text_index:
                text_index[value] = len(texts)
                texts.append(value)
    text_inputs = processor(text=texts, return_tensors="pt", padding=True)
    text_inputs = {key: value.to(device) for key, value in text_inputs.items()}
    with torch.inference_mode():
        text_features = functional.normalize(
            model.get_text_features(**text_inputs).pooler_output, dim=-1
        ).cpu()

    for start in range(0, len(rows), 8):
        batch = rows[start : start + 8]
        audio_arrays = []
        for row in batch:
            waveform, sample_rate = torchaudio.load(row["audio_path"])
            require(sample_rate == 48_000, f"unexpected sample rate for {row['trial_id']}")
            audio_arrays.append(waveform.mean(dim=0).numpy())
        audio_inputs = processor(
            audio=audio_arrays,
            sampling_rate=48_000,
            return_tensors="pt",
            padding=True,
        )
        audio_inputs = {key: value.to(device) for key, value in audio_inputs.items()}
        with torch.inference_mode():
            audio_features = functional.normalize(
                model.get_audio_features(**audio_inputs).pooler_output, dim=-1
            ).cpu()
        for row, audio_feature in zip(batch, audio_features, strict=True):
            positive = float(
                audio_feature @ text_features[text_index[row["evaluation_positive_caption"]]]
            )
            confuser_scores = [
                float(audio_feature @ text_features[text_index[value]])
                for value in row["confuser_captions"]
            ]
            strongest_index = max(range(len(confuser_scores)), key=confuser_scores.__getitem__)
            row["clap_positive_similarity"] = positive
            row["clap_strongest_confuser_similarity"] = confuser_scores[strongest_index]
            row["clap_strongest_confuser"] = row["confuser_captions"][strongest_index]
            row["clap_semantic_margin"] = positive - confuser_scores[strongest_index]
    del model, processor, text_features
    gc.collect()
    if torch.cuda.is_available():
        torch.cuda.empty_cache()


def evaluate_audiobox(rows: list[dict[str, Any]], model_root: Path, package_root: Path) -> None:
    sys.path.insert(0, str(package_root.resolve()))
    import torch
    import torchaudio
    from audiobox_aesthetics.model.aes import AXES_NAME, AesMultiOutput

    model = AesMultiOutput.from_pretrained(model_root, local_files_only=True).eval()
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    model.to(device)
    target_frames = 160_000
    for start in range(0, len(rows), 4):
        batch = rows[start : start + 4]
        waveforms = []
        masks = []
        for row in batch:
            waveform, sample_rate = torchaudio.load(row["audio_path"])
            waveform = torchaudio.functional.resample(
                waveform.mean(dim=0, keepdim=True), sample_rate, 16_000
            )
            actual_frames = min(waveform.shape[-1], target_frames)
            waveform = torch.nn.functional.pad(
                waveform[..., :target_frames], (0, max(0, target_frames - actual_frames))
            )
            mask = torch.zeros_like(waveform, dtype=torch.bool)
            mask[..., :actual_frames] = True
            waveforms.append(waveform)
            masks.append(mask)
        model_batch = {
            "wav": torch.stack(waveforms).to(device),
            "mask": torch.stack(masks).to(device),
        }
        with torch.inference_mode():
            predictions = model(model_batch)
        for row_index, row in enumerate(batch):
            for axis in AXES_NAME:
                normalized = float(predictions[axis][row_index].cpu())
                transform = model.target_transform[axis]
                row[f"audiobox_{axis.lower()}"] = (
                    normalized * transform["std"] + transform["mean"]
                )
    del model
    gc.collect()
    if torch.cuda.is_available():
        torch.cuda.empty_cache()


def add_structural_metrics(rows: list[dict[str, Any]]) -> None:
    import numpy as np
    import torchaudio

    for row in rows:
        waveform, sample_rate = torchaudio.load(row["audio_path"])
        mono = waveform.mean(dim=0).numpy().astype(np.float64)
        frame = max(1, sample_rate // 100)
        usable = len(mono) - (len(mono) % frame)
        envelope = np.sqrt(np.mean(mono[:usable].reshape(-1, frame) ** 2, axis=1) + 1e-12)
        threshold = max(float(envelope.max()) * 0.35, float(np.median(envelope)) * 2.5)
        peak_indices = []
        minimum_distance = 12
        for index in range(1, len(envelope) - 1):
            if envelope[index] >= threshold and envelope[index] >= envelope[index - 1] and envelope[index] > envelope[index + 1]:
                if not peak_indices or index - peak_indices[-1] >= minimum_distance:
                    peak_indices.append(index)
                elif envelope[index] > envelope[peak_indices[-1]]:
                    peak_indices[-1] = index
        window_count = min(20, max(1, len(envelope)))
        window_rms = np.array([part.mean() for part in np.array_split(envelope, window_count)])
        stationarity_cv = float(window_rms.std() / max(window_rms.mean(), 1e-9))
        seam_frames = min(len(mono) // 4, sample_rate // 20)
        seam_error = float(
            np.sqrt(np.mean((mono[:seam_frames] - mono[-seam_frames:]) ** 2) + 1e-12)
            / max(float(np.sqrt(np.mean(mono**2) + 1e-12)), 1e-9)
        )
        spectrum = np.abs(np.fft.rfft(mono)) ** 2
        frequencies = np.fft.rfftfreq(len(mono), 1 / sample_rate)
        high_frequency_ratio = float(
            spectrum[frequencies >= 6_000].sum() / max(float(spectrum.sum()), 1e-12)
        )
        row["structural_event_peak_count"] = len(peak_indices)
        row["structural_stationarity_cv"] = stationarity_cv
        row["structural_loop_seam_error"] = seam_error
        row["structural_high_frequency_ratio"] = high_frequency_ratio
        if row["category"] == "ambience":
            row["structural_check_passed"] = stationarity_cv <= 0.8 and len(peak_indices) <= 4
        elif row["category"] == "ui":
            row["structural_check_passed"] = 1 <= len(peak_indices) <= 3
        else:
            row["structural_check_passed"] = 1 <= len(peak_indices) <= 2


def choose_threshold(rows: list[dict[str, Any]]) -> dict[str, Any]:
    negative_rows = [row for row in rows if not row["human_usable"]]
    positive_rows = [row for row in rows if row["human_usable"]]
    positive_scenarios = {row["scenario_id"] for row in rows if row["human_usable"]}
    negative_scenarios = {row["scenario_id"] for row in rows if not row["human_usable"]}
    require(positive_scenarios.isdisjoint(negative_scenarios), "human labels must be scenario-consistent")

    # The frozen set contains only one positive scenario, so k-fold positive generalization cannot
    # be estimated honestly. Instead, select a conservative one-class boundary using only the seven
    # negative scenario groups, add a fixed v1 safety margin, and evaluate the positive scenario as
    # a completely held-out group. No positive score participates in threshold selection.
    margin_threshold = max(row["clap_semantic_margin"] for row in negative_rows) + 0.01
    aesthetic_threshold = 3.0
    accepted = [
        row
        for row in rows
        if row["signal_qa_passed"]
        and row["clap_semantic_margin"] >= margin_threshold
        and min(row["audiobox_pq"], row["audiobox_cu"]) >= aesthetic_threshold
        and row["structural_check_passed"]
    ]
    false_accepts = sum(not row["human_usable"] for row in accepted)
    true_accepts = sum(row["human_usable"] for row in accepted)
    best = {
        "selection_method": "scenario_disjoint_negative_only_boundary_v1",
        "threshold_selection_used_positive_labels": False,
        "fixed_semantic_safety_margin": 0.01,
        "clap_semantic_margin_min": margin_threshold,
        "audiobox_min_pq_cu": aesthetic_threshold,
        "structural_check_required": True,
        "false_accept_count": false_accepts,
        "true_accept_count": true_accepts,
        "accepted_trial_ids": [row["trial_id"] for row in accepted],
        "negative_selection_item_count": len(negative_rows),
        "positive_holdout_item_count": len(positive_rows),
        "positive_scenario_count": len(positive_scenarios),
        "negative_scenario_count": len(negative_scenarios),
        "positive_generalization_estimated": False,
    }
    best["scenario_grouped_holdout_valid"] = (
        len(positive_scenarios) == 1
        and len(negative_scenarios) == 7
        and positive_scenarios.isdisjoint(negative_scenarios)
    )
    best["calibration_gate_passed"] = (
        false_accepts == 0
        and true_accepts >= 4
        and best["scenario_grouped_holdout_valid"]
    )
    return best


def main() -> int:
    args = parse_args()
    require(
        sha256_file(args.clap_root / "pytorch_model.bin") == CLAP_WEIGHT_SHA256,
        "CLAP weight hash mismatch",
    )
    require(
        sha256_file(args.audiobox_root / "model.safetensors") == AES_WEIGHT_SHA256,
        "Audiobox weight hash mismatch",
    )
    rows = build_rows(args)
    evaluate_clap(rows, args.clap_root)
    evaluate_audiobox(rows, args.audiobox_root, args.python_packages)
    add_structural_metrics(rows)
    selected_threshold = choose_threshold(rows)
    public_rows = []
    for row in rows:
        value = dict(row)
        value.pop("audio_path")
        public_rows.append(value)
    report = {
        "schema_version": "1.0.0",
        "evaluator_profile": EVALUATOR_PROFILE,
        "model_packs": {
            "clap": {
                "repo_id": "laion/clap-htsat-unfused",
                "revision": CLAP_REVISION,
                "weight_sha256": CLAP_WEIGHT_SHA256,
                "license": "Apache-2.0",
            },
            "audiobox_aesthetics": {
                "repo_id": "facebook/audiobox-aesthetics",
                "revision": AES_REVISION,
                "weight_sha256": AES_WEIGHT_SHA256,
                "license": "CC-BY-4.0",
            },
        },
        "calibration_set": {
            "item_count": len(rows),
            "human_positive_count": sum(row["human_usable"] for row in rows),
            "human_negative_count": sum(not row["human_usable"] for row in rows),
            "human_review_sha256": sha256_file(args.human_review),
            "answer_key_sha256": sha256_file(args.answer_key),
            "generation_manifest_sha256": sha256_file(args.generation_manifest),
            "prompt_manifest_sha256": sha256_file(args.prompt_manifest),
        },
        "selected_threshold": selected_threshold,
        "items": public_rows,
        "new_audio_generated": False,
        "user_listening_required": False,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        canonical_json(report).encode("utf-8")
    ).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "output": str(args.output),
                "selected_threshold": selected_threshold,
                "report_payload_sha256": report["report_payload_sha256"],
            },
            ensure_ascii=False,
        )
    )
    return 0 if selected_threshold["calibration_gate_passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
