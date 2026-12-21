"""Summarize JSON from window.__festivalRenderTrace() in an isolated build."""
import argparse
import json
import math
import statistics
from pathlib import Path

SEGMENTS = {
    "game_main_app": ("frame:begin", "app:last"),
    "extract_and_recovery": ("app:last", "render:begin"),
    "apply_extract_and_prepare_assets": ("render:begin", "assets:done"),
    "mesh_and_view_preparation": ("assets:done", "views:done"),
    "queue_and_sort": ("views:done", "queue+sort:done"),
    "prepare_buffers_and_bind_groups": ("queue+sort:done", "prepare:done"),
    "pipeline_queue_and_graph_entry": ("prepare:done", "graph:begin"),
    "graph_camera_and_prepass": ("graph:begin", "opaque:begin"),
    "opaque_encoding": ("opaque:begin", "opaque:done"),
    "transparent_encoding": ("opaque:done", "transparent:done"),
    "postprocess_encoding": ("transparent:done", "post-process:done"),
    "graph_submit_and_finish": ("graph:before-submit", "graph:done"),
    "auxiliary_submit_and_present": ("graph:done", "render+present:done"),
    "cleanup": ("render+present:done", "cleanup:done"),
    "active_frame_wall": ("frame:begin", "cleanup:done"),
}

def percentile(values, p):
    return sorted(values)[max(0, math.ceil(len(values) * p) - 1)]

def stats(values):
    return {"n": len(values),
            "p50_ms": round(statistics.median(values), 3),
            "p95_ms": round(percentile(values, .95), 3),
            "max_ms": round(max(values), 3)} if values else {"n": 0}

def summarize(data, warm_frames=0):
    ids = {label: i for i, label in enumerate(data["labels"])}
    windows = data["frames"][warm_frames:]
    values = {k: [] for k in SEGMENTS}
    values.update(real_frame_interval=[], outside_marked_frame=[])
    prev = None
    partial = 0
    for f in windows:
        phases = f["phases"]
        def read(label):
            ix = ids.get(label)
            if ix is None or ix >= len(phases):
                return None
            x = phases[ix]
            return x if isinstance(x, (int, float)) and math.isfinite(x) else None
        start, end = read("frame:begin"), read("cleanup:done")
        if start is None or end is None or start > end:
            partial += 1
            continue
        for k, (la, lb) in SEGMENTS.items():
            a, b = read(la), read(lb)
            if a is not None and b is not None and a <= b:
                values[k].append(b - a)
        if prev and f["id"] == prev[0] + 1:
            period, remainder = start - prev[1], start - prev[2]
            if period > 0:
                values["real_frame_interval"].append(period)
            if remainder >= 0:
                values["outside_marked_frame"].append(remainder)
        prev = f["id"], start, end
    return {"samples": len(windows), "partial": partial,
            "backend": data.get("backend"), "canvas": data.get("canvas"),
            "phase_stats": {k: stats(v) for k, v in values.items()}}

if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("trace", type=Path)
    cli.add_argument("--discard", type=int, default=0, help="Initial frames to discard")
    args = cli.parse_args()
    if args.discard < 0:
        cli.error("--discard must be >= 0")
    print(json.dumps(summarize(json.loads(args.trace.read_text(encoding="utf-8")), args.discard),
                     indent=2))
