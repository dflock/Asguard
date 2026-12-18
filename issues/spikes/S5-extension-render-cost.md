# S5: Is rendering slower with an extension registry?

**Type:** spike · **Blocks:** nothing · **Time box:** 2 hours

Spike code is thrown away. Findings go in a new section of `spike/RESULTS.md`, and decisions go in the plan.

## Question

In the 2026-12-18 recheck, rendering took 1.6 s without extensions and 2.4–4.0 s with a no-op normalizer registered. The runs were noisy. If the slowdown is real, it's worth raising upstream together with U2.

## Method

- Run `scale corpus` five times each way, with and without `ASGUARD_SPIKE_EXTENSIONS=1`, on an idle machine.
- Optionally run single-threaded to remove scheduling noise.

## Output

- Median render times either way, recorded in `spike/RESULTS.md`, and whether to mention the slowdown in U2.
