from __future__ import annotations

import unittest

import worker


EXPECTED_PRESETS = {
    "warm-underscore",
    "epic-orchestral",
    "atmospheric-shimmer",
    "organic-rhythm",
    "sacred-choral",
}

EXPECTED_INSTRUMENTS = {
    "grand-piano-bed",
    "electric-piano-cp80",
    "organ-quiet",
    "strings-section-sustain",
    "strings-section-pizzicato",
    "brass-horn-section",
    "woodwind-clarinet-layer",
    "timpani-roll-bed",
    "concert-harp",
    "marimba-layer",
    "glockenspiel-accent",
    "vibraphone-bed",
    "timpani-hit-accent",
    "snare-rhythm-layer",
    "cymbal-swell-accent",
    "choir-pad",
}


class InstrumentLayerPresetTests(unittest.TestCase):
    def test_five_closed_presets_cover_all_sixteen_authorized_mappings(self) -> None:
        self.assertEqual(set(worker.PRESETS), EXPECTED_PRESETS)
        selected = {
            stem["instrument_id"]
            for preset in worker.PRESETS.values()
            for stem in preset["stems"]
        }
        self.assertEqual(selected, EXPECTED_INSTRUMENTS)

    def test_sampled_choir_is_confined_to_the_sacred_background_preset(self) -> None:
        choir_uses = [
            preset_id
            for preset_id, preset in worker.PRESETS.items()
            if any(stem["instrument_id"] == "choir-pad" for stem in preset["stems"])
        ]
        self.assertEqual(choir_uses, ["sacred-choral"])
        choir_stem = next(
            stem
            for stem in worker.PRESETS["sacred-choral"]["stems"]
            if stem["instrument_id"] == "choir-pad"
        )
        self.assertIn("non-lyrical", choir_stem["role"])

    def test_every_stem_builds_deterministic_transposed_accompaniment(self) -> None:
        target_ticks = 8 * worker.BAR_TICKS
        for preset_id, preset in worker.PRESETS.items():
            for stem in preset["stems"]:
                instrument_id = stem["instrument_id"]
                first = worker._build_stem_events(
                    preset_id=preset_id,
                    instrument_id=instrument_id,
                    target_ticks=target_ticks,
                    structure=4,
                    seed=17,
                    target_tonic_pc=1,
                    target_mode="minor",
                )
                second = worker._build_stem_events(
                    preset_id=preset_id,
                    instrument_id=instrument_id,
                    target_ticks=target_ticks,
                    structure=4,
                    seed=17,
                    target_tonic_pc=1,
                    target_mode="minor",
                )
                self.assertEqual(first, second, f"{preset_id}/{instrument_id}")
                events, arrangement_note = first
                self.assertTrue(events, f"{preset_id}/{instrument_id}")
                self.assertTrue(arrangement_note)
                self.assertTrue(any(message[0] == 0x90 for _, _, message in events))
                self.assertTrue(any(message[0] == 0x80 for _, _, message in events))
                self.assertTrue(all(0 <= tick <= target_ticks for tick, _, _ in events))


if __name__ == "__main__":
    unittest.main()
