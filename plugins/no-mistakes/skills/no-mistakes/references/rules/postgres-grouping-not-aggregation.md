For catalog-backed grouping review, configure
`postgres-grouping-not-aggregation`
and run `no-mistakes check --root <root> --format json`. Read `advisories` and
filter their `target` by the five shape codes. No catalog means no findings.
The rule is always advisory; use normal source disable directives for measured
exceptions and async `check()` / `analyzeProject()` for repeated in-process work.
