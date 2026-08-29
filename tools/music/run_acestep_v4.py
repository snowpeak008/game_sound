"""Offline v4 ACE-Step runner: sft DiT selection without altering turbo runner."""

from __future__ import annotations

from pathlib import Path


SOURCE = Path(__file__).with_name("run_acestep_spike.py")


def replace_once(source: str, old: str, new: str) -> str:
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"v4 source anchor count is {count}, expected 1: {old!r}")
    return source.replace(old, new, 1)


def main() -> None:
    source = SOURCE.read_text(encoding="utf-8")
    source = replace_once(
        source,
        '    parser.add_argument("--quantization", choices=("none", "int8_weight_only"), default="none")\n',
        '    parser.add_argument("--dit-config-path", default="acestep-v15-sft")\n'
        '    parser.add_argument("--dry-run", action="store_true")\n'
        '    parser.add_argument("--quantization", choices=("none", "int8_weight_only"), default="none")\n',
    )
    source = replace_once(
        source,
        '        "acestep-v15-turbo/config.json",\n        "acestep-v15-turbo/model.safetensors",\n        "acestep-v15-turbo/silence_latent.pt",\n',
        '        f"{args.dit_config_path}/config.json",\n        f"{args.dit_config_path}/model.safetensors",\n',
    )
    source = replace_once(source, '        config_path="acestep-v15-turbo",\n', '        config_path=args.dit_config_path,\n')
    source = replace_once(
        source,
        '        "task_type": args.task_type,\n        "caption": args.caption,\n',
        '        "task_type": args.task_type,\n        "dit_config_path": args.dit_config_path,\n        "caption": args.caption,\n',
    )
    source = replace_once(
        source,
        '    args = parse_args()\n    args.output.mkdir(parents=True, exist_ok=True)\n    watchdog = start_watchdog(args)\n',
        '    args = parse_args()\n    if args.dry_run:\n'
        '        print(json.dumps({"ok": True, "dry_run": True, "dit_config_path": args.dit_config_path, '
        '"quantization": args.quantization, "thinking": args.thinking, "lm_model_path": args.lm_model_path, '
        '"lm_offload_to_cpu": args.lm_offload_to_cpu, "vae_device": args.vae_device, '
        '"offload_dit_to_cpu": args.offload_dit_to_cpu, "use_cot_metas": args.use_cot_metas, '
        '"use_cot_caption": args.use_cot_caption, "use_cot_language": args.use_cot_language, '
        '"use_constrained_decoding": args.use_constrained_decoding}, ensure_ascii=False))\n'
        '        return 0\n'
        '    args.output.mkdir(parents=True, exist_ok=True)\n    watchdog = start_watchdog(args)\n',
    )
    code = compile(source, str(SOURCE), "exec")
    namespace = {"__name__": "__main__", "__file__": str(SOURCE)}
    exec(code, namespace, namespace)


if __name__ == "__main__":
    main()
