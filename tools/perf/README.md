# perf

Performance regression checks for `asguard build`. Python 3 standard library only, on Linux.

```sh
python3 -I tools/perf/perf.py                 # check every site; exit 1 on a regression
python3 -I tools/perf/perf.py --sites site    # only some sites
python3 -I tools/perf/perf.py --save          # measure, and save the results as the baseline
```

## Sites

[`sites.toml`](sites.toml) lists the sites. Each site is built in `target/perf/<name>/`:

- **`site`**: duncanlock.net as #11 converted it. It's extracted from a pinned commit of `../duncanlock.net` with `git archive`, so later edits to the site don't change what's measured. The working tree isn't touched. About 0.15 s.
- **`corpus`**: the spike corpus, `spike/corpus`. It's the old Pelican content copied 100 times: 17,100 Pages to write and 57 MiB of AsciiDoc. Its content isn't converted, so it also measures reporting about 23,500 diagnostics, mostly `{static}` warnings. It's linked as the Content Folder. The folders that spike runs left beside the copies are ignored. If it's missing, `sites.toml` has the command that makes it. About 4.5 s.

## What's measured

Each site is built two ways, each with one warm-up run and then `runs` measured runs (`--runs` overrides it):

- **clean**: the Output Folder is deleted and the disk synced before each run, untimed, so every file is written;
- **rebuild**: nothing has changed since the last build, so Pages and Static Files that are up to date aren't written again.

Each run is `asguard build --timings` as a child process:

- **Time:** the wall time of the fastest run, because it's the least affected by whatever else the machine is doing.
- **Memory:** the median peak resident size, from `wait4`.
- **Phases:** the times from `--timings`: Site Model, checks, rendering, copying, the whole build, and printing diagnostics. They show which phase changed, but they don't fail the check.

A check fails when either of these is true:

- the time is more than `--tolerance` percent (default 10) slower than the baseline, and also at least `--floor` ms (default 15) slower;
- the memory is more than `--tolerance` percent larger than the baseline.

The floor keeps scheduling noise from failing the small site. Over repeated runs on a busy machine (load average about 6), times stayed within 4% of the baseline.

The check also fails if a site writes a different number of Pages from its baseline: the site changed, so the numbers can't be compared.

## Baselines

A baseline means something only on the machine that saved it. `baseline.json` records that machine's CPU, thread count and `rustc`, and the check warns when they differ. Save a new baseline with `--save`:

- after a change makes Asguard faster, or makes it slower on purpose;
- after changing a site in `sites.toml`;
- on a new machine.

Every run is also appended to `target/perf/history.jsonl`, so you can see trends.
