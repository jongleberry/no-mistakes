# `crap`

## Mixed LCOV reports

Bun can record zero hits for a function header even when Vitest V8
covers its body. With `lcovProviders`, the rule removes Bun zeroes on
whole JavaScript or TypeScript lines that cannot run separately, including
simple parameters and template continuations with only identifier substitutions.
A default parameter that calls a function or a conditional call inside a
template still counts. Other reports retain their own evidence. Without
the mapping, every report contributes its usual lines.

Header filtering covers plain, named-exported and default-exported function
declarations. Class methods, arrow functions and function expressions keep
their header misses. A mapping does not require additional reports.

## Why and when

CRAP (Change Risk Anti-Patterns) highlights functions with branching that tests
leave uncovered. The opt-in rule works for JavaScript, TypeScript, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python.

Go and Python accept LCOV as well as Go cover profiles and coverage.py JSON.
Run coverage before checking. Go counters apply to block start lines with
statements. Go import paths use the nearest `go.mod`, including nested modules.
Any Go file in the repository inventory can make a profile record ambiguous,
even if `include` or the rule's scope excludes it. If a record matches multiple
files, coverage is unusable for the selected matches, even with
`unknownCoverage: complexity`.
When checking a subdirectory, an outer `go.mod` can confirm that a file
shares a nested module's profile key. A shared filename or directory suffix
alone does not invalidate a known match. To credit coverage directly, keep
the module manifest inside the checked root or supply local paths.
Python uses
`executed_lines` and `missing_lines`. Both use the same score and baseline.
Python functions and Ruby methods use the first statement of the body as
the start of the coverage span, even when it shares the declaration line.

Run coverage before `check`. When no report supplies usable executable lines,
the rule names the attempted `lcovFiles` paths once per rule application.
With no paths configured, it says so. The explicit `unknownCoverage: complexity`
fallback still works without configured paths or with a readable empty report.
It scores files without records by complexity and does not report a missing input.
If a shard is unreadable and
another is usable, each selected function still follows the unanalyzable policy.

## What it catches

The rule combines McCabe cyclomatic complexity (`CC`) with the fraction of
executable LCOV lines hit inside the function span.

```text
score = CC² × (1 − coverage)³ + CC
```

A function with complexity 6 scores 42 with zero coverage, 10.5 with half
coverage, and 6 with full coverage. The rule compares the unrounded score.

For PHP, use LCOV records for the `.php` source paths. The rule uses the
same callable names as [complexity](complexity.md). Coverage for an anonymous
function or property hook starts at its first body statement. For an arrow
body it starts at the expression. Creating a closure on an earlier line
does not cover its body. When creation and execution share a line, LCOV
cannot distinguish creating the closure from calling it.
An uncovered PHP function with two nested `if` statements scores 12.

For Ruby, provide LCOV records for the `.rb` source paths. A block or lambda
has its own score. Its decisions do not increase the enclosing method's
complexity.

For Java and Kotlin, use LCOV records with source paths such as
`SF:src/Pricing.java` or `SF:src/Pricing.kt` and line hits in the original
source. The rule uses the same scopes and decisions as
[`complexity`](complexity.md) and scores each lambda separately.

## Valid example

With the example ceiling of 2, this function passes when both executable lines are hit.

```ts
// src/delivery.ts
export function deliveryFee(express: boolean) {
  if (express) return 9;
  return 4;
}
```

```text
// coverage/lcov.info
SF:src/delivery.ts
DA:3,1
DA:4,1
end_of_record
```

## Counterexample

The same function scores 6 when neither executable line is hit.

```ts
// src/delivery.ts
export function deliveryFee(express: boolean) {
  if (express) return 9;
  return 4;
}
```

```text
// coverage/lcov.info
SF:src/delivery.ts
DA:3,0
DA:4,0
end_of_record
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/crap.md).
