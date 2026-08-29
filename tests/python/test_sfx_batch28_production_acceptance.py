import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_builder():
    path = ROOT / "tools/sfx/build_system_interaction_production_acceptance.py"
    spec = importlib.util.spec_from_file_location("batch28_builder", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch28_automatic_analysis_closes_real_production_route():
    builder = load_builder()
    report = builder.analyze()
    assert report["item_count"] == 4
    assert report["summary"] == {
        "production_route_binding_pass_count": 4,
        "byte_stable_count": 4,
        "pcm24_contract_pass_count": 4,
        "signal_safety_pass_count": 4,
        "duration_pass_count": 4,
        "structure_window_pass_count": 4,
        "automatic_gate_passed": True,
    }
    assert report["qualification_granted"] is False


def test_batch28_review_package_is_fixed_and_non_qualifying():
    output = ROOT / "outputs/sfx-batch28/production-route-run-a"
    manifest = json.loads((output / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["selection_rule"] == "all_four_production_events_in_canonical_order_no_extension"
    assert [item["item_id"] for item in manifest["items"]] == [
        "production-confirm",
        "production-error",
        "production-warning",
        "production-notification",
    ]
    assert all(item["technical_passed"] for item in manifest["items"])
    assert manifest["qualification_granted"] is False
    page = (output / "review.html").read_text(encoding="utf-8")
    assert "固定 4 条" in page
    assert "select 等实验事件" in page


def test_batch28_item_response_uses_strict_save_contract():
    output = ROOT / "outputs/sfx-batch28/production-route-run-a"
    manifest = json.loads((output / "review-manifest.json").read_text(encoding="utf-8"))
    server_path = ROOT / "tools/sfx/serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("batch28_server", server_path)
    assert spec is not None and spec.loader is not None
    server = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(server)
    response = {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-22T00:00:00Z"},
        "decisions": [
            {
                "item_id": item["item_id"],
                "semantic_identity": "pass",
                "event_structure": "pass",
                "timbre_comfort": 3,
                "production_usable": True,
                "notes": "",
            }
            for item in manifest["items"]
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    assert server.validate_response(response, manifest) == response
    response["decisions"][0]["future"] = True
    try:
        server.validate_response(response, manifest)
    except ValueError:
        pass
    else:
        raise AssertionError("future item review fields must fail closed")
