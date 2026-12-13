# Mixed SQL and graph check

This workload separates worker scaling from the cost of adding a max-effort
SQL consumer to low-effort checks. Each copy keeps helper imports local.
Each run verifies that `src/1/entry.mts` reaches the forbidden file
`src/2/helpers.mts` through `src/2/query.mts`. The insert rule reads a shared
schema with a statement trigger, so excluding the schema can hide a finding
even when the file containing the insert stays in scope.

From the repository root, supply a checkout-built executable and an existing
scratch directory on disk.

```sh
python3 fixtures/performance/check-scope/measure.py "$binary" "$scratch" 2>"$scratch/timings.log"
```

Compare the full report hashes across worker counts. The two runs without
the insert rule are a cost control and should agree with each other.
Their timing difference includes fact demand and report generation. It
cannot isolate trigger replay. Compare the statement projection and trigger
timeline counters alongside fact preparation and rule wall times. Parallel
rule times overlap, and parse time is part of fact preparation.

For a before/after comparison on a shared host, use the same materialized
directory for both binaries and alternate their order. Compare
`invocation.dispatch` alongside `facts.prepare` because `total` includes time
waiting for the per-user invocation lock. Embedded SQL projection uses the
request's Rayon workers. It should change elapsed preparation time without
changing statement or fragment counts, parse failures, or the JSON hash.
Use one worker as the serial control.
