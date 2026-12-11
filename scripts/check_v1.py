#!/usr/bin/env python3
"""Validate v1 planning coverage; readiness requires separate executed evidence."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOMAINS = {
    "kinematics", "dynamics", "oscillations", "rotation", "noninertial",
    "gravity", "waves", "electrodynamics", "thermodynamics", "optics", "chaos",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--require-counts", action="store_true",
                        help="fail until at least 40 experiments and 10 labs have evidence")
    args = parser.parse_args()
    inventory = json.loads((ROOT / ".planning/v1_inventory.json").read_text())
    tasks = {task["id"]: task for task in
             json.loads((ROOT / ".planning/tasks.json").read_text())["tasks"]}
    counts = {}
    for category, minimum in [("experiments", 40), ("labs", 10)]:
        items = inventory[category]
        assert len(items) >= minimum, f"missing planned {category} coverage"
        assert len({item["id"] for item in items}) == len(items), f"duplicate {category} IDs"
        accepted = 0
        for item in items:
            assert item["task"] in tasks, f"unknown owner task: {item['id']}"
            assert item["status"] in {"planned", "in_progress", "review", "accepted"}
            if item["status"] == "accepted":
                assert item["evidence"], f"missing evidence: {item['id']}"
                for path in item["evidence"]:
                    resolved = (ROOT / path).resolve()
                    assert resolved.is_relative_to(ROOT), "evidence outside project"
                    assert resolved.is_file(), f"missing evidence file: {path}"
                accepted += 1
        counts[category] = accepted
        print(f"{category}: {len(items)} planned, {accepted} accepted / {minimum} required")
        if args.require_counts:
            assert accepted >= minimum, f"{category} acceptance count is incomplete"
    experiments = {item["id"] for item in inventory["experiments"]}
    assert DOMAINS <= {item["domain"] for item in inventory["experiments"]}
    assert all(item["experiment"] in experiments for item in inventory["labs"])
    print("Planning coverage valid. Counts alone do not establish complete v1 acceptance.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, AssertionError) as error:
        raise SystemExit(f"V1 validation failed: {error}")
