#!/usr/bin/env python3
"""Per-code clippy warning ratchet (LINT-15, LINT-16).

Reads `cargo clippy --message-format=json` output (no `-D warnings`), counts warnings per
lint code, keys code under `src/generated/` as `generated:<code>`, and exits 1 when any key
exceeds `clippy-warn-baseline.json` (a missing key counts as 0). Per-key comparison stops a
rise in generated code hiding behind a fall in hand-written code.
"""
import argparse
import json
import sys
from collections import Counter
from pathlib import Path

GENERATED = "src/generated/"


def count(lines) -> dict:
    counts: Counter = Counter()
    for line in lines:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if not isinstance(msg, dict) or msg.get("reason") != "compiler-message":
            continue
        m = msg.get("message") or {}
        code = (m.get("code") or {}).get("code")
        if m.get("level") != "warning" or not code:
            continue
        primary = next((s["file_name"] for s in m.get("spans", []) if s.get("is_primary")), "")
        key = f"generated:{code}" if primary.replace("\\", "/").startswith(GENERATED) else code
        counts[key] += 1
    return dict(counts)


def regressions(baseline: dict, current: dict) -> list:
    return [
        f"{key}: {n} warnings, baseline {baseline.get(key, 0)}"
        for key, n in sorted(current.items())
        if n > baseline.get(key, 0)
    ]


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--baseline", default="clippy-warn-baseline.json")
    ap.add_argument("--messages", default="-", help="clippy JSON messages file, - for stdin")
    ap.add_argument("--write", action="store_true", help="capture the baseline from the messages")
    args = ap.parse_args(argv)
    stream = sys.stdin if args.messages == "-" else open(args.messages, encoding="utf-8")
    with stream:
        current = count(stream)
    baseline_path = Path(args.baseline)
    if args.write:
        baseline_path.write_text(json.dumps(current, indent=2, sort_keys=True) + "\n")
        return 0
    try:
        baseline = json.loads(baseline_path.read_text())
    except (OSError, ValueError) as e:
        print(f"clippy ratchet: cannot read baseline {baseline_path}: {e}", file=sys.stderr)
        return 2
    bad = regressions(baseline, current)
    for line in bad:
        print(f"clippy ratchet: {line}", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
