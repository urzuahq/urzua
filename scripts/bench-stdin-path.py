#!/usr/bin/env python3
"""Fails when `urzua check --stdin-path` on one record of this repository's own
corpus takes more than the budget at p95 (MILE-398).

Each mode runs once untimed, which builds the scope index
(`urzua/scope-index-<build>.json` under the git common directory) when it is missing
(a judge's session pays that once), then 20 timed runs on the record's own
content. Modes: the work tree, and `--at HEAD`, the form a judge
calls. A run that does not produce a report (a could-not-run, exit 2, or
output that is not a report) fails the benchmark: a fast failure is not a pass.

Usage:
    python3 scripts/bench-stdin-path.py [--bin PATH] [--record PATH]
        [--runs N] [--budget SECONDS] [--mode worktree|at ...]
"""

import argparse
import json
import math
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_RECORD = "docs/adr/ADR-109-*.md"


def one_run(binary: str, record: str, content: bytes, extra: list) -> float:
    start = time.perf_counter()
    out = subprocess.run(
        [binary, "check", "--stdin-path", record, *extra],
        input=content,
        capture_output=True,
        cwd=ROOT,
    )
    elapsed = time.perf_counter() - start
    try:
        report = json.loads(out.stdout)
    except ValueError:
        report = None
    if out.returncode not in (0, 1) or not isinstance(report, dict) or "rules_executed" not in report:
        sys.exit(
            f"bench-stdin-path: `check --stdin-path {record} {' '.join(extra)}` produced no report "
            f"(exit {out.returncode}): {out.stdout[:400]!r} {out.stderr[:400]!r}"
        )
    return elapsed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", default=str(ROOT / "rust/target/release/urzua"))
    parser.add_argument("--record", default=None)
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--budget", type=float, default=1.5)
    parser.add_argument("--mode", action="append", choices=["worktree", "at"])
    args = parser.parse_args()

    if args.record:
        record = args.record
    else:
        found = sorted(ROOT.glob(DEFAULT_RECORD))
        if len(found) != 1:
            sys.exit(f"bench-stdin-path: {DEFAULT_RECORD} names {len(found)} records, not one")
        record = str(found[0].relative_to(ROOT))
    content = (ROOT / record).read_bytes()

    failed = False
    for mode in args.mode or ["worktree", "at"]:
        extra = ["--at", "HEAD"] if mode == "at" else []
        one_run(args.bin, record, content, extra)
        times = sorted(one_run(args.bin, record, content, extra) for _ in range(args.runs))
        p95 = times[math.ceil(0.95 * len(times)) - 1]
        verdict = "ok" if p95 <= args.budget else "OVER BUDGET"
        print(
            f"check --stdin-path {record}{' --at HEAD' if extra else ''}: {len(times)} runs, "
            f"min {times[0]:.3f}s median {times[len(times) // 2]:.3f}s p95 {p95:.3f}s "
            f"max {times[-1]:.3f}s (budget {args.budget:.2f}s) {verdict}"
        )
        failed |= p95 > args.budget
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
