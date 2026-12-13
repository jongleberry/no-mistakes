<!-- cspell:ignore toplevel -->

# `no-mistakes tests audit`

Compare a saved targeted plan with execution observations from a full-suite run.
This stateless command reads two artifacts; it does not run tests, discover files,
rebuild the graph, persist coverage, or verify the current checkout.

## Artifact contract, version 1

The plan envelope contains `schema_version: 1`, `provenance`, `plan` (the unchanged
JSON from `tests plan` or `tests impact`), `changed_files`, and `changed_symbols`.
`changed_files` must explicitly identify at least one changed file and match the
embedded plan inventory when that inventory is nonempty. An impact plan may have
an empty inventory; its envelope still requires the actual changed-file scope.
`changed_symbols` is an array of `{ file, symbol }`. For a file listed there,
only an exact symbol match counts as execution of the change; other changed
files match any execution of that file.
Symbol IDs must have the same meaning in the planner input and trace adapter:
do not guess exported IDs from runtime function names or line ranges.

- `checkout_revision`: lowercase 40- or 64-digit Git revision.
- `source_digest`: lowercase 64-digit SHA-256 identity of the complete source and
  configuration snapshot, including dirty files when the producer supports them.
- `scope_digest`: lowercase 64-digit SHA-256 identity of the full-suite
  runner/project/configuration/instrumentation scope.

These identities are **caller-supplied metadata**. Matching them prevents accidental
comparison across declared snapshots/scopes; the audit does not recompute or
cryptographically verify them. A revision alone cannot identify dirty sources.
Include external configs, generated inputs, and runtime dependencies in the
producer's snapshot/scope when they affect execution.

The observations artifact contains `schema_version: 1`, the same `provenance`,
`granularity: "per-test-file"`, `suite: "full"`, `complete: true`, and `tests`.
Each test record has `test_file`, `executed_files`, `executed_symbols` (the same
`{ file, symbol }` shape), and `trace_complete`. Every executed symbol's file
must also appear in `executed_files`. `test_file` identifies the inventory record;
its presence alone does not prove execution. Include the test file itself in
`executed_files` only when runner or instrumentation evidence proves source
evaluation. `complete` declares that the full-suite run
finished; `trace_complete` separately declares complete tracing for this file
within the declared file/symbol scope.

One observation record represents one test file. Merge all case, retry, and
project executions within the declared scope before producing that record;
union execution hits and mark the merged trace incomplete if any constituent
trace is incomplete. Duplicate test-file records and selected test files are
rejected. Duplicate execution hits are deduplicated. All paths must be normalized
root-relative slash paths: absolute paths, backslashes, drive prefixes, empty
components, `.`/`..`, and control characters are rejected. Unknown envelope and
observation fields are rejected.

Whole-suite aggregate Istanbul/V8 coverage cannot identify which test file
executed a changed file. It is unsupported input, even if every test passed.

## Observation limits

A per-test `coverage-final.json` from an isolated Istanbul run can provide
file-level observations for comparison with a `testsPlan()` result.
Merged coverage loses the identity of the test that exercised each file.
A file in a coverage map may have no executed statements, and file coverage
alone cannot prove that a particular symbol ran.

## Reading results

`missed_observed_tests` lists unselected test files that demonstrably executed
changed files or symbols, with `matched_files` and `matched_symbols` evidence.
`selected_observed_tests` gives the same evidence for selected files.
`selected_without_observed_execution` lists complete traces with no matching
execution, preserving static plan `reasons` for investigation.
`selected_without_observations` and `selected_with_incomplete_traces` represent
unknown evidence, not excess selection. Incomplete traces still contribute
positive hits. Output ordering is deterministic.

No observed misses **does not prove completeness**. Unexecuted branches,
uninstrumented code, indirect effects, and changed behavior remain outside the
observations. Negative evidence does not prove that a selected test is unnecessary.
Passing test outcomes provide no completeness proof. This comparison is at
file granularity, not individual test-case or runner-project granularity.
Every report includes these limitations.

Node API: `testsAudit({ plan, observations })` or
`testsAudit({ planJson, observationsJson })`. Each input accepts exactly one path
or artifact object/JSON text. The native async worker reads files, parses JSON
text, and normalizes snake_case/camelCase artifact keys; the facade preserves
file paths and text without decoding them on the JavaScript event loop. Results
use camelCase. `analyzeProject()` supports
`{ type: 'testsAudit', planJson, observationsJson }` and the same path options.
