#!/usr/bin/env bash
# Deterministic, dependency-free Rust model regression tests.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -f "$tmp"/model-*; rmdir "$tmp"' EXIT
for model in crowd_lighting crowd_motion crowd_wristbands show_character show_director camera_clock camera_editor camera_sky camera_panorama camera_flare fixture_slots beam_spectral micro_tower_optics beam_dialogue beam_sweep_clock color_editor sky_light_balance architectural_accents projection_mapping led_chase_phase dj_gesture dj_meter sky_mood promenade_surface midway_motion ferris_trim coaster_chase fountain_motion firework_canvas firework_smoke led_varied led_holographic led_mosaic led_mercury led_layout screen_cue_gate panel; do
  printf '\n== %s ==\n' "$model"
  printf '#[path="%s/src/%s.rs"] mod %s;\n' "$root" "$model" "$model" \
    | rustc --edition 2021 --test -o "$tmp/model-$model" -
  "$tmp/model-$model"
done
