<!-- cspell:ignore BAAB rustc codegen untimed -->

# valueFlowExclude performance comparison

## Summary

- **Measured pair:** baseline `1313ba390d1847da31d692aa699ecb4a87adc144`,
  candidate `3b43fd7773d34e4f3a3bfcd241d682e8d60957cc`.
- **Coverage:** the complete squash-merged [#7980](https://github.com/jongleberry/no-mistakes/pull/7980)
  diff, including its final warning formatting and shared-graph corrections.
- **Result:** on the saved 52,000-function input, median end-to-end wall time
  fell from 1.302 s with full value flow to 0.269 s with the exact exclusion.
  Median peak RSS fell from 580,420 KiB to 222,374 KiB.
- **Provenance limit:** this is a named-revision rerun, not evidence about which
  binaries produced the originally reported 1.97 s and 0.47 s. Those original
  revisions were not recorded and could not be recovered.

The raw per-process measurements are in
[release-observations.csv](../../fixtures/performance/value-flow-exclude/release-observations.csv);
build, input, host, ordering, and hash provenance are in
[release-observations-provenance.json](../../fixtures/performance/value-flow-exclude/release-observations-provenance.json).

## Why these revisions

`3b43fd7773` is the squash merge of #7980. Its only parent is `1313ba390d`, so
that parent/commit pair isolates the complete merged change without neighboring
`main` commits. Both sources are version 0.112.0 and share Cargo lock SHA-256
`07f79116fd05806e704f97f5c343e0f0a9e707783a3bb05c09cebf2adb088462`.

| Revision | Role | Measurement meaning |
| --- | --- | --- |
| `1313ba390d1847da31d692aa699ecb4a87adc144` | Baseline | `main` immediately before the squash merge; rejects `valueFlowExclude` as an unknown field |
| `3b43fd7773d34e4f3a3bfcd241d682e8d60957cc` | Candidate | Complete merged `valueFlowExclude` implementation and reporting |

The comparison does not separately measure initial implementation commit
`6cce54ff2ae34321db1490705b45a20413f7f965`; the original timings predated later
warning formatting, but their exact baseline and candidate were not recorded.
Measuring the squash pair covers the change users received rather than guessing
that history.

## Input and command

The committed [performance fixture](../../fixtures/performance/value-flow-exclude/README.md)
reconstructs the timed synthetic input described by #7925 and #7980. It preserves
#7925's timed application and generated-bundle bytes, with the bundle moved beside
the application as #7980 describes:

- `src/app.mts` constructs its own error class, producing an empty full-flow report.
- `src/vendor.min.js` is one generated line containing 52,000 synthetic functions.
- The bundle is 2,172,891 bytes with SHA-256
  `4af140f5a03a9dbf85c4c37a0d900feaae9a69810dda6e5e468d1cb4875e20f5`.
- `flow.yml` is the counter-configuration: the bundle remains in value flow.
- `skip.yml` adds exact `valueFlowExclude: ["src/vendor.min.js"]`.
- The corpus has no JSX/TSX source or `tsconfig.json`. Its configuration payload
  is the repository include list plus, for `skip.yml`, the one exact exclusion.

Every measured process uses the same public whole-check command shape as the
original comparison: release CLI, observer off, one job, JSON output.

```sh
no-mistakes check --jobs 1 --root <corpus> --config <corpus>/<config> --format json
```

The full-flow report exits 0 with empty findings. The
excluded report exits 1 with one `incomplete` entry and one warning; that output
difference is the intended semantic cost of opting out of caller evidence.

## Method

| Dimension | Value |
| --- | --- |
| Measurement date | 2026-12-20 |
| Host | Linux x86_64, Intel Core Ultra 7 270K Plus, 24 CPUs, 32 GB RAM |
| Measurement-host compiler | rustc 1.100.1 (`20ddd0171`); cargo 1.100.1 |
| Expected build recipe | `cargo build --locked --release -p no-mistakes` (default features) |
| Expected release profile | LTO, one codegen unit, symbols stripped, incremental compilation off |
| Baseline executable SHA-256 | `3a48077a42d9a0f6da9f47d6c54c9bcb42a89fccf6f5aced1766f11be0ece902` |
| Candidate executable SHA-256 | `fbefc19fb443fe593a7ba56eb953bb9ec0ed6db1c9d440fb0d5af7b657b35d92` |
| Ordering | One untimed warmup per arm per cell, then `ABBA`, `BAAB`, `ABBA`, `BAAB` |
| Samples | 8 per arm per cell, 32 measured processes total |
| Resource collection | Raw wall clock plus `wait4` user CPU, system CPU, and peak RSS |

The two revisions were checked out separately. Candidate file timestamps were
refreshed before its rebuild so Cargo could not reuse the baseline executable
after a timestamp-only comparison. The baseline executable was then frozen before
the candidate build. The driver also verified that the baseline exits 2 with an
`unknown field` error for `skip.yml`; the provenance artifact records that output hash.

The committed provenance artifact predates `provenanceVersion` 2. Its top-level
`rustc` and `cargo` values are measurement-host versions observed when sampling,
and its `buildCommand` and `buildProfile` values are the expected recipe rather
than metadata observed from either frozen executable's build. New driver runs
require schema-versioned build metadata for each executable, validate that its
source revisions match the measured revisions, and record it under `builds`.

Two cells were measured:

| Cell | Baseline | Candidate | Purpose |
| --- | --- | --- | --- |
| `control-flow` | `flow.yml` | `flow.yml` | Counter-comparison with no exclusion; reports must be byte-identical |
| `opt-in-exclude` | `flow.yml` | `skip.yml` | Feature comparison; the exclusion is the intentional configuration difference |

No builds or tests from this lane ran while sampling. The host is shared; its
recorded one-minute load rose from 2.12 to 7.37 during the first control cell and
remained above 6 during most of the feature cell. Raw load values are retained in
the CSV. Small control differences are therefore not interpreted as a runtime
improvement or regression.

## Results

Median wall and CPU seconds, with ranges in parentheses. RSS is median peak KiB.
CPU is user plus system time.

| Cell and arm | Wall seconds | CPU seconds | Peak RSS KiB |
| --- | ---: | ---: | ---: |
| Control, baseline/flow | 1.388 (1.307–2.068) | 1.375 (1.306–1.492) | 590,074 |
| Control, candidate/flow | 1.365 (1.297–1.645) | 1.364 (1.296–1.467) | 580,696 |
| Feature, baseline/flow | 1.302 (1.295–1.313) | 1.301 (1.294–1.312) | 580,420 |
| Feature, candidate/skip | 0.269 (0.253–0.284) | 0.268 (0.253–0.284) | 222,374 |

In the feature comparison, median wall time fell 79.3% and median peak RSS fell
61.7%. The control reports were byte-identical across baseline and candidate
(stdout SHA-256 `0c81f3b0dafacbff4e9fc6e5c750671cb8fe7e77ad5cbcaac844f703b5e96059`,
exit 0). Every excluded sample had the same intentional report (stdout SHA-256
`d7780ec74213184099e84d149c3a37f5240e536d9d779df2fbd6fd0d606c9442`, exit 1).

These numbers do not reproduce the original absolute 1.97 s and 0.47 s values;
they were measured on a different, explicitly recorded host and cover the final
squash-merged revision. They independently reproduce the same large reduction:
4.8× lower wall time and 2.6× lower peak RSS when the generated bundle is
excluded.
