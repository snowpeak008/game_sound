#!/usr/bin/env python3
"""Run the pinned TangoFlux Foley challenger against the frozen Woosh probe."""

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

from engine_protocol import (  # noqa: E402
    configure_offline_environment,
    inspect_pcm24_wav,
    sha256_file,
)
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402


SOURCE_REVISION = "164420faa2b3f8a28bb013ccde7006422a616fc7"
MODEL_REVISION = "367005e963cb3a9fb2e03a46104d7de23e34ceea"
TEXT_ENCODER_REVISION = "0613663d0d48ea86ba8cb3d7a44f0f65dc596a2a"
FOLEY_PACKAGE_ID = "sfx-tangoflux-foley-challenger-v1"
FOLEY_PURPOSE = "bounded_noncommercial_tangoflux_foley_challenger_not_qualification"
STRENGTH_PACKAGE_ID = "sfx-tangoflux-category-strength-probe-v1"
STRENGTH_PURPOSE = "bounded_noncommercial_tangoflux_category_strength_probe_not_qualification"
STEPS = 50
CFG = 4.0
DURATION_SECONDS = 5.0
VRAM_CEILING_BYTES = 8_192 * 1024 * 1024

RUNTIME_ARTIFACTS = {
    "models/TangoFlux/config.json": (
        252,
        "78cd6ee6a99d8e94dbc2b6d3bedd7e5046fcef1b7bbb062b06d43802a6bdbc4a",
    ),
    "models/TangoFlux/tangoflux.safetensors": (
        3_437_051_960,
        "720ae39607a6aa95c2c8f6a49457268b0ce2a5cd4ef0b34d2eea756553cdb588",
    ),
    "models/TangoFlux/vae.safetensors": (
        624_490_208,
        "d73619a1d1e1dc48e606632931ffce440b4959ce2a4ed5a3522c3bb573b103be",
    ),
    "models/flan-t5-large/config.json": (
        662,
        "bfa5beeb5a4630a97f043f071b9b5d858c842604cff5db874680f33b56090c8c",
    ),
    "models/flan-t5-large/generation_config.json": (
        147,
        "f5a1c7e2be8092018d8835128987edf0111637dd98e90599cc80310fef75d95a",
    ),
    "models/flan-t5-large/model.safetensors": (
        3_132_668_804,
        "a9dd06ce490f139af36e9eb77dd3758b4fd07a08a73d5a1abe5ff2591e2d388e",
    ),
    "models/flan-t5-large/special_tokens_map.json": (
        2_201,
        "5c87151ef0f72a99d1f766a4c418bd2a1f90aaa30a8e22fe5eca9641daebb64f",
    ),
    "models/flan-t5-large/spiece.model": (
        791_656,
        "d60acb128cf7b7f2536e8f38a5b18a05535c9e14c7a355904270e15b0945ea86",
    ),
    "models/flan-t5-large/tokenizer.json": (
        2_424_064,
        "fe2ebbbbde2985be723e0ce18217853e4020c5e9d35bd07be2c27ab9d3ead57a",
    ),
    "models/flan-t5-large/tokenizer_config.json": (
        2_539,
        "5d19985330a9123285cc583fc60616d083aa9df7435812b5d8bb3e749f435d56",
    ),
}

FOLEY_SCENARIOS = [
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
        "expectation_zh": "四次节奏自然的重靴踏压干燥厚雪，每步都有清晰颗粒挤压和松脆雪声；不能像砂石、雨声或连续噪声。",
        "prompt": "Four slow heavy tactical boot footsteps compressing deep dry powder snow, with a crisp granular crunch and soft packed-snow squeeze on every separate step. Close-miked isolated Foley, steady natural walking rhythm, no wind, no rain, no voices, no music, no background ambience.",
        "seeds": [510047, 510059],
    },
    {
        "pair_id": "steel-plate-footsteps",
        "label_zh": "空心铁板上的战术靴脚步",
        "expectation_zh": "四次重靴踏在空心钢板上，每步有清晰金属冲击和短促低频共振；不能像敲锅、枪声或持续机器噪声。",
        "prompt": "Four heavy tactical boot footsteps walking on a hollow steel floor plate, each separate step producing a sharp solid metal impact followed by a short low resonant ring. Close-miked isolated Foley, steady natural walking rhythm, no machinery, no gunfire, no voices, no music, no background ambience.",
        "seeds": [510071, 510089],
    },
]

STRENGTH_SCENARIOS = [
    {
        "pair_id": "concrete-footsteps",
        "label_zh": "室内水泥地脚步",
        "expectation_zh": "四次普通鞋底踩在干燥水泥地面的独立脚步，节奏自然、没有雪地或金属材质；不能有人声、枪声、音乐或持续环境噪声。",
        "prompt": "Four natural medium-weight footsteps in ordinary shoes walking across a dry indoor concrete floor, each footstep clearly separated with a short dull hard-surface impact. Close-miked simple Foley, no snow, no metal floor, no voices, no gunfire, no music, no background ambience.",
        "seeds": [520007, 520031],
    },
    {
        "pair_id": "wood-fire-continuous",
        "label_zh": "持续木柴燃烧",
        "expectation_zh": "稳定连续的木柴火焰、细密噼啪和偶尔轻微爆裂，整体自然连贯；不能有音乐、人声、风暴或突兀机械声。",
        "prompt": "A close natural recording of a steady wood campfire burning continuously, layered soft flame movement, fine dry crackling, and occasional small ember pops. Coherent realistic fire texture throughout, no music, no voices, no storm, no machinery.",
        "seeds": [520047, 520059],
    },
    {
        "pair_id": "arcane-energy-field",
        "label_zh": "持续奥术能量场",
        "expectation_zh": "连续、统一的魔法能量纹理，包含低沉脉动、细密闪烁与空间涌动，能作为技能蓄力或区域效果底层；不能出现旋律、说话或现实车辆。",
        "prompt": "A continuous coherent arcane energy field for a fantasy game, deep controlled magical pulses, fine crystalline sparks, and a slowly swirling spatial energy texture. Sustained skill-charge ambience, no melody, no spoken words, no vehicle, no realistic machinery.",
        "seeds": [520071, 520089],
    },
]


class ProbeError(RuntimeError):
    """Fail-closed probe setup or runtime error."""


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8")
        + b"\n"
    )
    os.replace(temporary, path)


def verify_runtime(runtime_root: Path) -> list[dict[str, Any]]:
    if not runtime_root.is_absolute() or not runtime_root.is_dir():
        raise ProbeError("runtime root must be an existing absolute directory")
    try:
        revision = subprocess.check_output(
            ["git", "-C", str(runtime_root), "rev-parse", "HEAD"],
            text=True,
            timeout=10,
        ).strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise ProbeError("cannot inspect TangoFlux source revision") from error
    if revision != SOURCE_REVISION:
        raise ProbeError("TangoFlux source revision drift")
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
    return artifacts


def artifact(output: Path, path: Path) -> dict[str, Any]:
    return {
        "path": path.relative_to(output).as_posix(),
        "sha256": sha256_file(path),
        **inspect_pcm24_wav(path),
    }


def load_model(runtime_root: Path):
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    sys.path.insert(0, str(runtime_root))
    with contextlib.redirect_stdout(sys.stderr):
        import torch
        from diffusers import AutoencoderOobleck
        from safetensors.torch import load_file
        from tangoflux.model import TangoFlux

    if torch.__version__ != "2.4.0+cu124":
        raise ProbeError(f"pinned CUDA torch required, got {torch.__version__}")
    if not torch.cuda.is_available():
        raise ProbeError("CUDA is required")
    if torch.cuda.get_device_name(0) != "NVIDIA GeForce RTX 3060 Ti":
        raise ProbeError("unexpected GPU identity")
    if not torch.cuda.is_bf16_supported():
        raise ProbeError("GPU does not support the pinned BF16 path")

    model_dir = runtime_root / "models" / "TangoFlux"
    text_encoder_dir = runtime_root / "models" / "flan-t5-large"
    with (model_dir / "config.json").open("r", encoding="utf-8") as handle:
        config = json.load(handle)
    started = time.perf_counter()
    with contextlib.redirect_stdout(sys.stderr):
        vae = AutoencoderOobleck()
        vae.load_state_dict(load_file(str(model_dir / "vae.safetensors")))
        model = TangoFlux(config, text_encoder_dir=str(text_encoder_dir))
        incompatible = model.load_state_dict(
            load_file(str(model_dir / "tangoflux.safetensors")), strict=False
        )
    if incompatible.unexpected_keys:
        raise ProbeError(f"unexpected model keys: {incompatible.unexpected_keys}")
    expected_missing = {"text_encoder.encoder.embed_tokens.weight"}
    if set(incompatible.missing_keys) != expected_missing:
        raise ProbeError(f"unexpected missing model keys: {incompatible.missing_keys}")
    device = torch.device("cuda")
    dtype = torch.bfloat16
    vae.eval().to(device=device, dtype=dtype)
    model.eval().to(device=device, dtype=dtype)
    torch.cuda.synchronize(device)
    return torch, model, vae, device, round(time.perf_counter() - started, 3)


def generate(
    runtime_root: Path,
    output: Path,
    runtime_artifacts: list[dict[str, Any]],
    mode: str,
    package_id: str,
    purpose: str,
    scenarios: list[dict[str, Any]],
) -> dict[str, Any]:
    original_cwd = Path.cwd()
    os.chdir(runtime_root)
    items: list[dict[str, Any]] = []
    try:
        torch, model, vae, device, load_seconds = load_model(runtime_root)
        with contextlib.redirect_stdout(sys.stderr):
            import soundfile as sf
            import torchaudio.functional as audio_functional

        torch.backends.cudnn.benchmark = False
        torch.backends.cudnn.deterministic = True
        torch.use_deterministic_algorithms(True, warn_only=True)
        planned = [
            (scenario, side, seed)
            for scenario in scenarios
            for side, seed in zip(("A", "B"), scenario["seeds"], strict=True)
        ]
        if mode == "smoke":
            planned = planned[:1]
        for ordinal, (scenario, side, seed) in enumerate(planned, start=1):
            trial_id = f"{scenario['pair_id']}-{side.lower()}"
            started = time.perf_counter()
            print(
                f"[tangoflux-foley] {ordinal}/{len(planned)} {trial_id} seed {seed}",
                flush=True,
            )
            torch.cuda.empty_cache()
            torch.cuda.reset_peak_memory_stats(device)
            with (
                torch.inference_mode(),
                torch.autocast(device_type="cuda", dtype=torch.bfloat16),
                contextlib.redirect_stdout(sys.stderr),
            ):
                latent = model.inference_flow(
                    scenario["prompt"],
                    duration=DURATION_SECONDS,
                    num_inference_steps=STEPS,
                    guidance_scale=CFG,
                    seed=seed,
                    disable_progress=True,
                )
                generated = vae.decode(latent.transpose(2, 1)).sample[0]
            torch.cuda.synchronize(device)
            peak_allocated = int(torch.cuda.max_memory_allocated(device))
            peak_reserved = int(torch.cuda.max_memory_reserved(device))
            if peak_allocated >= VRAM_CEILING_BYTES:
                raise ProbeError("worker allocation exceeded the 8 GiB VRAM ceiling")
            waveform = generated[:, : int(DURATION_SECONDS * 44_100)]
            waveform = waveform.detach().to(torch.float32).cpu()
            del latent, generated
            torch.cuda.empty_cache()
            if waveform.ndim != 2 or waveform.shape[0] != 2:
                raise ProbeError(f"unexpected waveform shape: {tuple(waveform.shape)}")
            if not bool(torch.isfinite(waveform).all()):
                raise ProbeError("waveform contains NaN or infinity")
            max_abs = float(waveform.abs().max())
            if max_abs <= 0:
                raise ProbeError("waveform is silent")
            if max_abs > 1.0:
                waveform = waveform / max_abs
            waveform_48k = audio_functional.resample(waveform, 44_100, 48_000)
            mastered = apply_mastering(
                waveform_48k,
                48_000,
                "foley_natural",
                torch_module=torch,
                audio_functional=audio_functional,
            )
            raw_path = output / "raw" / f"{trial_id}.wav"
            mastered_path = output / "mastered" / f"{trial_id}.wav"
            sf.write(
                raw_path,
                waveform_48k.T.numpy(),
                48_000,
                format="WAV",
                subtype="PCM_24",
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
                    "duration_millis": int(DURATION_SECONDS * 1000),
                    "cfg_milli": int(CFG * 1000),
                    "steps": STEPS,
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
            del waveform, waveform_48k
    finally:
        os.chdir(original_cwd)

    manifest = {
        "schema_version": "1.0.0",
        "package_id": package_id if mode == "full" else f"{package_id}-smoke",
        "purpose": purpose if mode == "full" else f"{purpose}_technical_smoke",
        "provider": "declare-lab-tangoflux",
        "model_revision": MODEL_REVISION,
        "text_encoder_revision": TEXT_ENCODER_REVISION,
        "source_revision": SOURCE_REVISION,
        "license_scope": "internal_noncommercial_research_only",
        "created_at_utc": utc_now(),
        "runtime_artifacts": runtime_artifacts,
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "torch_version": torch.__version__,
        "cuda_version": torch.version.cuda,
        "gpu_name": torch.cuda.get_device_name(0),
        "dtype": "torch.bfloat16",
        "load_seconds": load_seconds,
        "expected_trial_count": len(items),
        "terminal_trial_count": len(items),
        "items": items,
        "human_review_item_count": 6 if mode == "full" else 0,
        "qualification_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(
        canonical_json(manifest)
    ).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)
    return manifest


def build_review(
    output: Path,
    generation: dict[str, Any],
    package_id: str,
    purpose: str,
    scenarios: list[dict[str, Any]],
    notice_zh: str,
) -> Path:
    review = output / "review"
    review.mkdir()
    by_pair_side = {
        (item["pair_id"], item["side"]): item for item in generation["items"]
    }
    pairs = []
    cards = []
    for scenario in scenarios:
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
                f'<div class="variant"><h3>版本 {side}</h3>'
                f'<audio controls preload="metadata" src="{html.escape(destination.name)}"></audio>'
                f'<fieldset><legend>目标声音能否一听识别？</legend>'
                f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="pass">能</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="fail">不能</label></fieldset>'
                f'<fieldset><legend>事件次数、顺序与起落结构是否正确？</legend>'
                f'<label><input type="radio" name="{pair_id}-{side}-structure" value="pass">正确</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-structure" value="fail">错误</label></fieldset>'
                f'<label>听感舒适度（1 差—5 好）<select data-side="{side}" data-kind="comfort">'
                '<option value="">请选择</option>'
                + "".join(
                    f'<option value="{value}">{value}</option>' for value in range(1, 6)
                )
                + "</select></label>"
                f'<fieldset><legend>是否准确满足本组当前需求，无需重做即可作为候选？</legend>'
                f'<label><input type="radio" name="{pair_id}-{side}-usable" value="yes">能</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-usable" value="no">不能</label></fieldset>'
                f'<fieldset><legend>如果不满足当前需求，声音本身能否转作其他资产？</legend>'
                f'<label><input type="radio" name="{pair_id}-{side}-reusable" value="yes">可以转用</label>'
                f'<label><input type="radio" name="{pair_id}-{side}-reusable" value="no">完全不可用</label></fieldset>'
                f'<input data-side="{side}" data-kind="reuse-description" maxlength="200" '
                f'placeholder="若可以转用，请写明更像什么声音或适合什么用途"></div>'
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
                ("A", "A 更好"),
                ("B", "B 更好"),
                ("both", "两者都可用"),
                ("neither", "两者都不可用"),
            )
        )
        cards.append(
            f'<section data-pair="{pair_id}"><h2>{html.escape(scenario["label_zh"])}</h2>'
            f'<p class="expectation">目标：{html.escape(scenario["expectation_zh"])}</p>'
            f'<div class="grid">{"".join(audio_blocks)}</div>'
            f'<fieldset><legend>总体结论</legend>{preference}</fieldset>'
            '<textarea maxlength="500" placeholder="可选：记录最明显的问题"></textarea></section>'
        )
    public_manifest = {
        "schema_version": "1.0.0",
        "package_id": package_id,
        "purpose": purpose,
        "selection_rule": "three_predeclared_scenarios_two_frozen_seeds_each_no_extension",
        "generation_manifest_sha256": sha256_file(output / "generation-manifest.json"),
        "pair_count": 3,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(review / "review-manifest.json", public_manifest)
    page = (
        REVIEW_HTML.replace("__NOTICE__", html.escape(notice_zh))
        .replace("__CARDS__", "".join(cards))
        .replace("__MANIFEST__", json.dumps(public_manifest, ensure_ascii=False))
    )
    (review / "review.html").write_text(page, encoding="utf-8")
    return review


REVIEW_HTML = r"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>候选模型拟音挑战</title><style>
:root{color-scheme:dark}body{font:16px system-ui;max-width:1100px;margin:30px auto;padding:0 20px;background:#0d1015;color:#edf1f7}.notice{padding:16px;border:1px solid #53647a;border-radius:12px;background:#171d26}.expectation{color:#c7d2df}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px}.variant,section{border:1px solid #394452;border-radius:12px;background:#151a21;padding:16px}section{margin:22px 0}.variant h3{margin-top:0}audio,textarea,input[data-kind="reuse-description"]{display:block;width:100%;box-sizing:border-box;margin:10px 0}fieldset{margin:12px 0;border-color:#3c4653}label{display:inline-block;margin:6px 16px 6px 0}select{margin-left:8px}textarea{min-height:64px}button{padding:12px 22px;font-weight:700}#progress{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}@media(max-width:760px){.grid{grid-template-columns:1fr}}
</style></head><body><h1>候选模型拟音挑战</h1><div class="notice"><p>__NOTICE__</p><p>请分别判断“是否满足当前需求”和“跑题后能否转作其他资产”；本轮不会直接授予产品资格。</p></div><div id="progress">已完成 0 / 3</div>__CARDS__<button id="submit">提交并保存到项目</button><script>
const manifest=__MANIFEST__;const sections=[...document.querySelectorAll('section')];
function variant(section,side){const id=section.dataset.pair;const semantic=section.querySelector(`input[name="${id}-${side}-semantic"]:checked`);const structure=section.querySelector(`input[name="${id}-${side}-structure"]:checked`);const usable=section.querySelector(`input[name="${id}-${side}-usable"]:checked`);const reusable=section.querySelector(`input[name="${id}-${side}-reusable"]:checked`);const comfort=section.querySelector(`select[data-side="${side}"]`).value;const reuseDescription=section.querySelector(`input[data-side="${side}"][data-kind="reuse-description"]`).value.trim();return{semantic_identity:semantic?.value||'',event_structure:structure?.value||'',timbre_comfort:comfort?Number(comfort):0,production_usable:usable?usable.value==='yes':null,off_target_reusable:reusable?reusable.value==='yes':null,reuse_description:reuseDescription}}
function decision(section){const id=section.dataset.pair;return{pair_id:id,variants:{A:variant(section,'A'),B:variant(section,'B')},preference:section.querySelector(`input[name="${id}-preference"]:checked`)?.value||'',notes:section.querySelector('textarea').value.trim()}}
function complete(value){return['A','B'].every(side=>{const item=value.variants[side];return['pass','fail'].includes(item.semantic_identity)&&['pass','fail'].includes(item.event_structure)&&item.timbre_comfort>=1&&typeof item.production_usable==='boolean'&&typeof item.off_target_reusable==='boolean'&&(!item.off_target_reusable||item.reuse_description.length>0)})&&['A','B','both','neither'].includes(value.preference)}
function update(){document.querySelector('#progress').textContent=`已完成 ${sections.map(decision).filter(complete).length} / ${sections.length}`}
document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){alert('请完成全部 3 组必选项');sections[missing].scrollIntoView();return}if(!['http:','https:'].includes(location.protocol)){alert('请使用项目提供的本地评审地址，不能直接打开 file 页面提交。');return}const payload={schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{kind:'human',reviewed_at_utc:new Date().toISOString()},decisions,human_review_complete:true,qualification_granted:false};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已保存：'+body.responseFile)}catch(error){button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}};
</script></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--mode", choices=("smoke", "full"), default="full")
    parser.add_argument("--suite", choices=("foley", "strength"), default="foley")
    args = parser.parse_args()
    if args.suite == "foley":
        package_id = FOLEY_PACKAGE_ID
        purpose = FOLEY_PURPOSE
        scenarios = FOLEY_SCENARIOS
        notice_zh = "共 3 组，每组两个预先固定的种子。需求、种子与后处理和上一轮 Woosh DFlow 完全一致；不按结果追加样本。"
    else:
        package_id = STRENGTH_PACKAGE_ID
        purpose = STRENGTH_PURPOSE
        scenarios = STRENGTH_SCENARIOS
        notice_zh = "共 3 组，每组两个预先固定的种子。本轮专门验证上一轮反馈揭示的可能优势：简单地面脚步、连续真实声景和连续魔法纹理；不按结果追加样本。"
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
    generation = generate(
        runtime_root,
        output,
        runtime_artifacts,
        args.mode,
        package_id,
        purpose,
        scenarios,
    )
    if generation["terminal_trial_count"] != generation["expected_trial_count"]:
        raise ProbeError("generation denominator incomplete")
    review = None
    if args.mode == "full":
        if generation["terminal_trial_count"] != 6:
            raise ProbeError("full probe requires exactly six terminal trials")
        review = build_review(
            output,
            generation,
            package_id,
            purpose,
            scenarios,
            notice_zh,
        )
    print(
        json.dumps(
            {
                "status": "ready_for_human_review" if review else "smoke_complete",
                "output": str(output),
                "review": str(review) if review else None,
                "trialCount": generation["terminal_trial_count"],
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
        print(f"TANGOFLUX_FOLEY_CHALLENGER_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
