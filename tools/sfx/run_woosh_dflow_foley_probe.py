#!/usr/bin/env python3
"""Generate a fixed three-pair Woosh-DFlow Foley optimization probe."""

from __future__ import annotations

import argparse
import contextlib
from datetime import datetime, timezone
import hashlib
import html
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))

from engine_protocol import (
    configure_offline_environment,
    inspect_pcm24_wav,
    sha256_file,
)  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402


SOURCE_REVISION = "f6ff658efc6d63dee9959964cd75c63415910a19"
MODEL_RELEASE = "v1.0.0"
PACKAGE_ID = "sfx-woosh-dflow-foley-optimization-probe-v1"
PURPOSE = "bounded_noncommercial_woosh_dflow_foley_optimization_probe_not_qualification"
CFG = 7.0
STEPS = 4
RENOISE = [0.0, 0.5, 0.5, 0.3]
VRAM_CEILING_BYTES = 8_192 * 1024 * 1024

RUNTIME_ARTIFACTS = {
    "checkpoints/Woosh-DFlow/config.yaml": (
        1223,
        "23bdcfb39fd6912ad39211343f2ad6bb30486c2db71532e19cb40623bef5bad5",
    ),
    "checkpoints/Woosh-DFlow/weights.safetensors": (
        1378890620,
        "c9fc4a2220fa4ba54e01611afe58e061854a58ad559eb56de2cca39112f7c8ef",
    ),
    "checkpoints/TextConditionerA/config.yaml": (
        518,
        "dc20d364243f0cb77e4493c1a44b07af3324ca13718ff5d0ec376455c14c9792",
    ),
    "checkpoints/TextConditionerA/weights.safetensors": (
        1425689504,
        "9f66e1877efd49e3198068ffac74d00a84df18e53189643373e2e777224856bb",
    ),
    "checkpoints/Woosh-AE/config.yaml": (
        577,
        "c859f5765f44dfe15c9af6798123afcd68e80dbb58420c6113ceccfd10867157",
    ),
    "checkpoints/Woosh-AE/weights.safetensors": (
        884664420,
        "48e0d864beee90b17d232c74b16e9878dadc73b4ae55e4f6939df3f559c5d88a",
    ),
}

SCENARIOS = [
    {
        "pair_id": "cargo-case-opening",
        "label_zh": "重型航空运输箱开启",
        "expectation_zh": "两次金属锁扣释放，随后短促气压泄放、沉重金属箱盖滑开并明确停止；不能像枪声、车辆、音乐或杂乱环境录音。",
        "prompt": "Close-miked heavy military aluminum cargo case opening: two thick metal latches snap open, followed by a short pneumatic hiss, a motorized metal lid sliding upward, and one deep mechanical stop. Dry isolated game Foley, no music, no voices, no gunfire, no vehicle, no background ambience.",
        "seeds": [510007, 510031],
    },
    {
        "pair_id": "snow-footsteps",
        "label_zh": "雪地战术靴脚步",
        "expectation_zh": "四次节奏自然的重靴踩压干燥厚雪，每步都有清楚的颗粒挤压和松脆雪声；不能像砂石、雨声或连续噪声。",
        "prompt": "Four slow heavy tactical boot footsteps compressing deep dry powder snow, with a crisp granular crunch and soft packed-snow squeeze on every separate step. Close-miked isolated Foley, steady natural walking rhythm, no wind, no rain, no voices, no music, no background ambience.",
        "seeds": [510047, 510059],
    },
    {
        "pair_id": "steel-plate-footsteps",
        "label_zh": "空心铁板上的战术靴脚步",
        "expectation_zh": "四次重靴踩在空心钢板上，每步有清晰金属冲击和短促低频共振；不能像敲锅、枪声或持续机器噪声。",
        "prompt": "Four heavy tactical boot footsteps walking on a hollow steel floor plate, each separate step producing a sharp solid metal impact followed by a short low resonant ring. Close-miked isolated Foley, steady natural walking rhythm, no machinery, no gunfire, no voices, no music, no background ambience.",
        "seeds": [510071, 510089],
    },
]


class ProbeError(RuntimeError):
    """Fail-closed probe setup or runtime error."""


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def verify_runtime(runtime_root: Path) -> list[dict[str, Any]]:
    if not runtime_root.is_absolute() or not runtime_root.is_dir():
        raise ProbeError("runtime root must be an existing absolute directory")
    try:
        revision = subprocess.check_output(
            ["git", "-C", str(runtime_root), "rev-parse", "HEAD"], text=True, timeout=10
        ).strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise ProbeError("cannot inspect Woosh source revision") from error
    if revision != SOURCE_REVISION:
        raise ProbeError("Woosh source revision drift")
    artifacts = []
    for relative, (expected_bytes, expected_sha) in RUNTIME_ARTIFACTS.items():
        path = runtime_root / relative
        if not path.is_file() or path.stat().st_size != expected_bytes:
            raise ProbeError(f"runtime artifact bytes drift: {relative}")
        actual_sha = sha256_file(path)
        if actual_sha != expected_sha:
            raise ProbeError(f"runtime artifact hash drift: {relative}")
        artifacts.append(
            {"path": relative, "bytes": expected_bytes, "sha256": actual_sha}
        )
    tokenizer_cache = runtime_root / "checkpoints" / "huggingface-cache"
    if not tokenizer_cache.is_dir():
        raise ProbeError("pinned RoBERTa tokenizer cache is missing")
    return artifacts


def move_condition(value: Any, device: Any) -> Any:
    if hasattr(value, "to"):
        return value.to(device)
    if isinstance(value, dict):
        return {key: move_condition(item, device) for key, item in value.items()}
    if isinstance(value, list):
        return [move_condition(item, device) for item in value]
    if isinstance(value, tuple):
        return tuple(move_condition(item, device) for item in value)
    return value


def artifact(output: Path, path: Path) -> dict[str, Any]:
    return {
        "path": path.relative_to(output).as_posix(),
        "sha256": sha256_file(path),
        **inspect_pcm24_wav(path),
    }


def generate(
    runtime_root: Path, output: Path, runtime_artifacts: list[dict[str, Any]]
) -> dict[str, Any]:
    tokenizer_cache = runtime_root / "checkpoints" / "huggingface-cache"
    os.environ["HF_HOME"] = str(tokenizer_cache)
    os.environ["HF_HUB_CACHE"] = str(tokenizer_cache / "hub")
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    sys.path.insert(0, str(runtime_root))
    original_cwd = Path.cwd()
    os.chdir(runtime_root)
    items: list[dict[str, Any]] = []
    try:
        with contextlib.redirect_stdout(sys.stderr):
            import soundfile as sf
            import torch
            import torchaudio.functional as audio_functional
            from woosh.components.base import LoadConfig
            from woosh.inference.flowmap_sampler import sample_euler
            from woosh.model.flowmap_from_pretrained import FlowMapFromPretrained

        if not torch.cuda.is_available():
            raise ProbeError("CUDA is required")
        device = torch.device("cuda")
        torch.backends.cudnn.benchmark = False
        torch.backends.cudnn.deterministic = True
        torch.use_deterministic_algorithms(True, warn_only=True)
        torch.cuda.empty_cache()
        print("[woosh-foley-probe] loading pinned model on CPU", flush=True)
        with contextlib.redirect_stdout(sys.stderr):
            model = FlowMapFromPretrained(
                LoadConfig(path="checkpoints/Woosh-DFlow")
            ).eval()

        ordinal = 0
        for scenario in SCENARIOS:
            for side, seed in zip(("A", "B"), scenario["seeds"], strict=True):
                ordinal += 1
                trial_id = f"{scenario['pair_id']}-{side.lower()}"
                started = time.perf_counter()
                print(
                    f"[woosh-foley-probe] {ordinal}/6 {trial_id} seed {seed}",
                    flush=True,
                )
                generator = torch.Generator(device="cpu").manual_seed(seed)
                with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                    cond_cpu = model.get_cond(
                        {"audio": None, "description": [scenario["prompt"]]},
                        no_dropout=True,
                        device="cpu",
                    )
                cond = move_condition(cond_cpu, device)
                noise = torch.randn(
                    1, 128, 501, generator=generator, dtype=torch.float32
                ).to(device)
                model.dit.to(device)
                torch.cuda.empty_cache()
                torch.cuda.reset_peak_memory_stats(device)
                with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                    latent = sample_euler(
                        model=model,
                        noise=noise,
                        cond=cond,
                        num_steps=STEPS,
                        renoise=RENOISE,
                        cfg=CFG,
                    )
                torch.cuda.synchronize(device)
                peak_allocated = int(torch.cuda.max_memory_allocated(device))
                peak_reserved = int(torch.cuda.max_memory_reserved(device))
                latent_cpu = latent.cpu()
                del latent, noise, cond, cond_cpu
                model.dit.to("cpu")
                torch.cuda.empty_cache()
                model.autoencoder.to(device)
                torch.cuda.reset_peak_memory_stats(device)
                with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                    generated = model.autoencoder.inverse(latent_cpu.to(device))
                torch.cuda.synchronize(device)
                peak_allocated = max(
                    peak_allocated, int(torch.cuda.max_memory_allocated(device))
                )
                peak_reserved = max(
                    peak_reserved, int(torch.cuda.max_memory_reserved(device))
                )
                waveform = generated[0].detach().to(torch.float32).cpu()
                del generated, latent_cpu
                model.autoencoder.to("cpu")
                torch.cuda.empty_cache()
                if peak_reserved >= VRAM_CEILING_BYTES:
                    raise ProbeError("worker exceeded the 8 GiB VRAM ceiling")
                if (
                    waveform.ndim != 2
                    or waveform.shape[0] != 1
                    or waveform.shape[1] < 2
                ):
                    raise ProbeError("unexpected waveform shape")
                if not bool(torch.isfinite(waveform).all()):
                    raise ProbeError("waveform contains NaN or infinity")
                max_abs = float(waveform.abs().max())
                if max_abs > 1.0:
                    waveform = waveform / max_abs
                waveform = waveform.repeat(2, 1)
                mastered = apply_mastering(
                    waveform,
                    48_000,
                    "foley_natural",
                    torch_module=torch,
                    audio_functional=audio_functional,
                )
                raw_path = output / "raw" / f"{trial_id}.wav"
                mastered_path = output / "mastered" / f"{trial_id}.wav"
                sf.write(
                    raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24"
                )
                sf.write(
                    mastered_path,
                    mastered.waveform.T.cpu().numpy(),
                    48_000,
                    format="WAV",
                    subtype="PCM_24",
                )
                items.append(
                    {
                        "trial_id": trial_id,
                        "ordinal": ordinal,
                        "pair_id": scenario["pair_id"],
                        "side": side,
                        "seed": seed,
                        "prompt_text": scenario["prompt"],
                        "prompt_sha256": hashlib.sha256(
                            canonical_json(scenario["prompt"])
                        ).hexdigest(),
                        "cfg_milli": int(CFG * 1000),
                        "steps": STEPS,
                        "renoise_milli": [int(value * 1000) for value in RENOISE],
                        "generation_seconds": round(time.perf_counter() - started, 3),
                        "raw": artifact(output, raw_path),
                        "mastered": artifact(output, mastered_path),
                        "technical_passed": mastered.passed,
                        "technical_failure_reasons": list(mastered.failure_reasons),
                        "gpu_peak_allocated_bytes": peak_allocated,
                        "gpu_peak_reserved_bytes": peak_reserved,
                        "qualification_granted": False,
                    }
                )
                del waveform
    finally:
        os.chdir(original_cwd)

    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "provider": "sony-woosh-dflow-public",
        "model_release": MODEL_RELEASE,
        "source_revision": SOURCE_REVISION,
        "weight_license": "CC-BY-NC-4.0",
        "created_at_utc": utc_now(),
        "runtime_artifacts": runtime_artifacts,
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "expected_trial_count": 6,
        "terminal_trial_count": len(items),
        "items": items,
        "human_review_item_count": 6,
        "qualification_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(
        canonical_json(manifest)
    ).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)
    return manifest


def build_review(output: Path, generation: dict[str, Any]) -> Path:
    review = output / "review"
    review.mkdir()
    by_pair_side = {
        (item["pair_id"], item["side"]): item for item in generation["items"]
    }
    pairs = []
    cards = []
    for scenario in SCENARIOS:
        pair_id = scenario["pair_id"]
        variants = {}
        audio_blocks = []
        for side in ("A", "B"):
            item = by_pair_side[(pair_id, side)]
            source = output / item["mastered"]["path"]
            destination = review / f"{pair_id}-{side.lower()}.wav"
            shutil.copyfile(source, destination)
            variants[side] = {
                "token": f"{pair_id}-{side.lower()}",
                "audio_path": destination.name,
                "audio_sha256": sha256_file(destination),
                "technical_passed": item["technical_passed"],
            }
            audio_blocks.append(
                f'<div class="variant"><h3>版本 {side}</h3><audio controls preload="metadata" '
                f'src="{html.escape(destination.name)}"></audio>'
                f"<fieldset><legend>目标声音能否一听识别？</legend>"
                f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="pass">能</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="fail">不能</label></fieldset>'
                f"<fieldset><legend>事件次数、顺序与起落结构是否正确？</legend>"
                f'<label><input type="radio" name="{pair_id}-{side}-structure" value="pass">正确</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-structure" value="fail">错误</label></fieldset>'
                f'<label>听感舒适度（1差–5好）<select data-side="{side}" data-kind="comfort">'
                '<option value="">请选择</option>'
                + "".join(
                    f'<option value="{value}">{value}</option>' for value in range(1, 6)
                )
                + "</select></label>"
                f"<fieldset><legend>无需重做，能否作为项目候选？</legend>"
                f'<label><input type="radio" name="{pair_id}-{side}-usable" value="yes">能</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-usable" value="no">不能</label></fieldset></div>'
            )
        pairs.append(
            {
                "pair_id": pair_id,
                "label_zh": scenario["label_zh"],
                "expectation_zh": scenario["expectation_zh"],
                "variants": variants,
            }
        )
        preference = "".join(
            f'<label><input type="radio" name="{pair_id}-preference" value="{value}">{label}</label>'
            for value, label in (
                ("A", "A更好"),
                ("B", "B更好"),
                ("both", "两者都可用"),
                ("neither", "两者都不可用"),
            )
        )
        cards.append(
            f'<section data-pair="{pair_id}"><h2>{html.escape(scenario["label_zh"])}</h2>'
            f'<p class="expectation">目标：{html.escape(scenario["expectation_zh"])}</p>'
            f'<div class="grid">{"".join(audio_blocks)}</div>'
            f"<fieldset><legend>总体结论</legend>{preference}</fieldset>"
            '<textarea maxlength="500" placeholder="可选：记录最明显的问题"></textarea></section>'
        )
    public_manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "three_frozen_prompts_two_predeclared_seeds_each_no_extension",
        "generation_manifest_sha256": sha256_file(output / "generation-manifest.json"),
        "pair_count": 3,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(review / "review-manifest.json", public_manifest)
    page = REVIEW_HTML.replace("__CARDS__", "".join(cards)).replace(
        "__MANIFEST__", json.dumps(public_manifest, ensure_ascii=False)
    )
    (review / "review.html").write_text(page, encoding="utf-8")
    return review


REVIEW_HTML = r"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Woosh DFlow 拟音优化验证</title><style>
:root{color-scheme:dark}body{font:16px system-ui;max-width:1100px;margin:30px auto;padding:0 20px;background:#0d1015;color:#edf1f7}.notice{padding:16px;border:1px solid #53647a;border-radius:12px;background:#171d26}.expectation{color:#c7d2df}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px}.variant,section{border:1px solid #394452;border-radius:12px;background:#151a21;padding:16px}section{margin:22px 0}.variant h3{margin-top:0}audio,textarea{display:block;width:100%;margin:10px 0}fieldset{margin:12px 0;border-color:#3c4653}label{display:inline-block;margin:6px 16px 6px 0}select{margin-left:8px}textarea{min-height:64px}button{padding:12px 22px;font-weight:700}#progress{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}@media(max-width:760px){.grid{grid-template-columns:1fr}}
</style></head><body><h1>Woosh DFlow 拟音优化验证</h1><div class="notice"><p>共3组、每组两个预先固定seed，只判断实际项目可用性。A/B使用同一优化提示词、CFG与母带；不按结果追加样本。</p><p>这是公开CC BY-NC权重的内部非商业质量验证，不授予模型资格。</p></div><div id="progress">已完成 0 / 3</div>__CARDS__<button id="submit">提交并保存到项目</button><script>
const manifest=__MANIFEST__;const sections=[...document.querySelectorAll('section')];
function variant(section,side){const id=section.dataset.pair;const semantic=section.querySelector(`input[name="${id}-${side}-semantic"]:checked`);const structure=section.querySelector(`input[name="${id}-${side}-structure"]:checked`);const usable=section.querySelector(`input[name="${id}-${side}-usable"]:checked`);const comfort=section.querySelector(`select[data-side="${side}"]`).value;return{semantic_identity:semantic?.value||'',event_structure:structure?.value||'',timbre_comfort:comfort?Number(comfort):0,production_usable:usable?usable.value==='yes':null}}
function decision(section){const id=section.dataset.pair;return{pair_id:id,variants:{A:variant(section,'A'),B:variant(section,'B')},preference:section.querySelector(`input[name="${id}-preference"]:checked`)?.value||'',notes:section.querySelector('textarea').value.trim()}}
function complete(value){return['A','B'].every(side=>['pass','fail'].includes(value.variants[side].semantic_identity)&&['pass','fail'].includes(value.variants[side].event_structure)&&value.variants[side].timbre_comfort>=1&&typeof value.variants[side].production_usable==='boolean')&&['A','B','both','neither'].includes(value.preference)}
function update(){document.querySelector('#progress').textContent=`已完成 ${sections.map(decision).filter(complete).length} / ${sections.length}`}
document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){alert('请完成全部3组必选项');sections[missing].scrollIntoView();return}if(!['http:','https:'].includes(location.protocol)){alert('请使用项目提供的本地评审地址，不能直接打开file页面提交。');return}const payload={schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{kind:'human',reviewed_at_utc:new Date().toISOString()},decisions,human_review_complete:true,qualification_granted:false};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已保存：'+body.responseFile)}catch(error){button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}};
</script></body></html>"""


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8")
        + b"\n"
    )
    os.replace(temporary, path)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    runtime_root = args.runtime_root.resolve()
    output = args.output.resolve()
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise ProbeError("output must be absolute and its parent must already exist")
    if output.exists():
        raise ProbeError("output already exists; probe never overwrites evidence")
    output.mkdir()
    for name in ("raw", "mastered"):
        (output / name).mkdir()
    runtime_artifacts = verify_runtime(runtime_root)
    generation = generate(runtime_root, output, runtime_artifacts)
    if generation["terminal_trial_count"] != 6:
        raise ProbeError("generation denominator incomplete")
    review = build_review(output, generation)
    print(
        json.dumps(
            {
                "status": "ready_for_human_review",
                "output": str(output),
                "review": str(review),
                "trialCount": 6,
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ProbeError as error:
        print(f"WOOSH_DFLOW_FOLEY_PROBE_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
