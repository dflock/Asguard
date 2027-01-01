#!/usr/bin/env python3
"""Performance regression check for `asguard build`.

Builds each site in `sites.toml` with the release `asguard` binary, a few
times, and compares with `baseline.json`:

    tools/perf/perf.py                  # check every site; exit 1 on a regression
    tools/perf/perf.py --sites site     # only some sites
    tools/perf/perf.py --save           # measure and save a new baseline

Each site is measured two ways, `runs` times each after one warm-up run:

- clean: the Output Folder is deleted (and the disk synced) before each run,
  untimed, so every file is written;
- rebuild: nothing changed since the last build, so nothing needs writing.

Time is the fastest run, which is the least affected by
whatever else the machine is doing; memory is the median peak resident size.
A check fails when time is more than `--tolerance` percent and at least
`--floor` ms slower than the baseline, or memory is more than `--tolerance`
percent larger. The phase times from `asguard build --timings` are shown to
help find which phase changed, but don't fail the check.

Baselines only mean something on the machine that saved them, so the
baseline records the CPU and thread count, and the check warns when they
differ. Every run is also appended to `target/perf/history.jsonl`.

Standard library only; Linux (peak memory comes from `wait4`).
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tarfile
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tools" / "perf"
WORK = ROOT / "target" / "perf"
BINARY = ROOT / "target" / "release" / "asguard"

TIMINGS = re.compile(r"^Timings: (.*)$", re.MULTILINE)
WROTE = re.compile(r"^Wrote (\d+) Pages?", re.MULTILINE)
PHASES = ["Site Model", "checks", "rendering", "copying", "build", "diagnostics"]


def main() -> int:
    args = arguments()
    sites = tomllib.loads((HERE / "sites.toml").read_text())["sites"]
    names = args.sites or list(sites)
    unknown = [name for name in names if name not in sites]
    if unknown:
        sys.exit(f"perf.py: no site {', '.join(unknown)} in sites.toml")

    build_asguard()
    machine = machine_info()
    baseline_path = HERE / "baseline.json"
    baseline = json.loads(baseline_path.read_text()) if baseline_path.exists() else None
    if baseline and not args.save:
        warn_if_other_machine(baseline["machine"], machine)
    load = os.getloadavg()[0]
    if load > (os.cpu_count() or 1) / 2:
        print(f"warning: load average is {load:.1f}; times will be noisy", file=sys.stderr)

    results = {}
    for name in names:
        site = sites[name]
        site_dir = prepare(name, site)
        output = output_folder(site_dir)
        runs = args.runs or site.get("runs", 5)
        print(f"{name}: {site.get('description', '')}, {runs} runs", flush=True)
        results[f"{name} clean"] = measure(site_dir, runs, clean=output)
        results[f"{name} rebuild"] = measure(site_dir, runs)
    record_history(machine, results)

    if args.save:
        saved = baseline["sites"] if baseline else {}
        saved.update(results)
        baseline_path.write_text(
            json.dumps({"machine": machine, "sites": saved}, indent=2) + "\n"
        )
        for name, result in results.items():
            show(name, result, None, args)
        print(f"Saved {baseline_path.relative_to(ROOT)}")
        return 0

    failed = False
    for name, result in results.items():
        base = (baseline or {}).get("sites", {}).get(name)
        failed |= show(name, result, base, args)
    if not baseline:
        print("No baseline yet: run with --save to save one.")
    return 1 if failed else 0


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--sites", type=lambda s: s.split(","), help="comma-separated site names")
    parser.add_argument("--runs", type=int, help="runs per site, instead of sites.toml's")
    parser.add_argument("--save", action="store_true", help="save the results as the baseline")
    parser.add_argument("--tolerance", type=float, default=10.0, help="percent (default 10)")
    parser.add_argument("--floor", type=float, default=15.0, help="ms a time must also grow by (default 15)")
    return parser.parse_args()


def build_asguard() -> None:
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--quiet", "-p", "asguard"],
        cwd=ROOT,
        check=True,
    )


def prepare(name: str, site: dict) -> Path:
    """The Site Directory to build, under `target/perf/`."""
    site_dir = WORK / name
    if "commit" in site:
        stamp = site_dir / ".perf-commit"
        if not (stamp.exists() and stamp.read_text() == site["commit"]):
            print(f"{name}: extracting {site['commit'][:12]} from {site['repo']}", flush=True)
            shutil.rmtree(site_dir, ignore_errors=True)
            site_dir.mkdir(parents=True)
            archive = subprocess.Popen(
                ["git", "-C", str(ROOT / site["repo"]), "archive", site["commit"]],
                stdout=subprocess.PIPE,
            )
            with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
                tar.extractall(site_dir, filter="data")
            if archive.wait() != 0:
                sys.exit(f"perf.py: git archive failed for {name}")
            stamp.write_text(site["commit"])
        return site_dir

    content = ROOT / site["content"]
    if not content.is_dir():
        sys.exit(f"perf.py: {content} is missing; make it with:\n  {site.get('make', '?')}")
    site_dir.mkdir(parents=True, exist_ok=True)
    (site_dir / "site.toml").write_text(site["site_toml"].lstrip())
    link = site_dir / "content"
    if not link.is_symlink() or link.resolve() != content.resolve():
        if link.is_symlink():
            link.unlink()
        link.symlink_to(content.resolve())
    return site_dir


def output_folder(site_dir: Path) -> Path:
    """The site's Output Folder, as `asguard config` reports it."""
    config = subprocess.run(
        [str(BINARY), "--site", str(site_dir), "config"],
        capture_output=True, text=True, check=True,
    ).stdout
    output = tomllib.loads(config).get("output", "output")
    return site_dir / output


def run_once(site_dir: Path) -> dict:
    """One `asguard build`: wall time, peak memory and the phase times."""
    command = [str(BINARY), "--site", str(site_dir), "build", "--timings", "--failure-level", "none"]
    started = time.perf_counter()
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    stdout = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    wall = time.perf_counter() - started
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode != 0:
        sys.exit(f"perf.py: asguard build failed for {site_dir} ({process.returncode})\n{stdout}")
    timings = TIMINGS.search(stdout)
    wrote = WROTE.search(stdout)
    if not timings or not wrote:
        sys.exit(f"perf.py: unexpected output from asguard build:\n{stdout}")
    phases = {}
    for part in timings.group(1).split(", "):
        phase, value = part.rsplit(" ", 2)[0], part.rsplit(" ", 2)[1]
        phases[phase] = float(value)
    return {
        "wall_ms": wall * 1000,
        "peak_kib": usage.ru_maxrss,
        "pages": int(wrote.group(1)),
        "phases_ms": phases,
    }


def measure(site_dir: Path, runs: int, clean: Path | None = None) -> dict:
    """Run the build `runs` times after a warm-up; with `clean`, delete that
    Output Folder before each run."""
    def one() -> dict:
        if clean is not None:
            shutil.rmtree(clean, ignore_errors=True)
            os.sync()
        return run_once(site_dir)

    one()
    samples = [one() for _ in range(runs)]
    pages = {sample["pages"] for sample in samples}
    if len(pages) != 1:
        sys.exit(f"perf.py: Pages written changed between runs: {sorted(pages)}")
    return {
        "pages": pages.pop(),
        "runs": runs,
        "wall_ms": round(min(s["wall_ms"] for s in samples), 1),
        "wall_median_ms": round(statistics.median(s["wall_ms"] for s in samples), 1),
        "peak_kib": int(statistics.median(s["peak_kib"] for s in samples)),
        "phases_ms": {
            phase: round(min(s["phases_ms"].get(phase, 0.0) for s in samples), 1)
            for phase in PHASES
        },
    }


def show(name: str, result: dict, base: dict | None, args: argparse.Namespace) -> bool:
    """Print one site's results against its baseline; true on a regression."""
    print(f"\n{name}: {result['pages']} Pages written, {result['runs']} runs")
    if base and base["pages"] != result["pages"]:
        print(
            f"  FAIL: the baseline wrote {base['pages']} Pages, so it can't be compared."
            " If the site changed on purpose, save a new baseline with --save."
        )
        return True
    rows = [("time (fastest)", "wall_ms", "ms", True)]
    rows += [(f"  {phase}", ("phases_ms", phase), "ms", False) for phase in PHASES]
    rows += [("time (median)", "wall_median_ms", "ms", False), ("peak memory", "peak_kib", "KiB", True)]
    failed = False
    print(f"  {'':16}{'baseline':>14}{'now':>14}{'change':>10}")
    for label, key, unit, checked in rows:
        now = pick(result, key)
        then = pick(base, key) if base else None
        if then is None:
            print(f"  {label:16}{'':>14}{fmt(now, unit):>14}")
            continue
        change = (now - then) / then * 100 if then else 0.0
        verdict = ""
        if checked:
            grew = now - then
            worse = change > args.tolerance and (unit != "ms" or grew > args.floor)
            verdict = "  FAIL" if worse else "  ok"
            failed |= worse
        elif change > args.tolerance and now - then > args.floor:
            verdict = "  slower"
        print(f"  {label:16}{fmt(then, unit):>14}{fmt(now, unit):>14}{change:>+9.1f}%{verdict}")
    return failed


def pick(result: dict | None, key):
    if result is None:
        return None
    if isinstance(key, tuple):
        return result.get(key[0], {}).get(key[1])
    return result.get(key)


def fmt(value: float, unit: str) -> str:
    if unit == "KiB":
        return f"{value / 1024:.0f} MiB"
    return f"{value / 1000:.2f} s" if value >= 1000 else f"{value:.1f} ms"


def machine_info() -> dict:
    cpu = "unknown"
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    except OSError:
        pass
    git = lambda *a: subprocess.run(  # noqa: E731
        ["git", *a], cwd=ROOT, capture_output=True, text=True
    ).stdout.strip()
    rustc = subprocess.run(["rustc", "-V"], capture_output=True, text=True).stdout.strip()
    return {
        "cpu": cpu,
        "threads": os.cpu_count(),
        "rustc": rustc,
        "asguard": git("rev-parse", "--short", "HEAD") + ("-dirty" if git("status", "--porcelain") else ""),
        "date": datetime.date.today().isoformat(),
    }


def warn_if_other_machine(then: dict, now: dict) -> None:
    if (then.get("cpu"), then.get("threads")) != (now["cpu"], now["threads"]):
        print(
            f"warning: the baseline is from {then.get('cpu')} with {then.get('threads')} threads;"
            f" this is {now['cpu']} with {now['threads']}. Save a baseline for this machine.",
            file=sys.stderr,
        )
    if then.get("rustc") != now["rustc"]:
        print(f"note: the baseline used {then.get('rustc')}; this is {now['rustc']}", file=sys.stderr)


def record_history(machine: dict, results: dict) -> None:
    WORK.mkdir(parents=True, exist_ok=True)
    with (WORK / "history.jsonl").open("a") as history:
        history.write(json.dumps({"machine": machine, "sites": results}) + "\n")


if __name__ == "__main__":
    sys.exit(main())
