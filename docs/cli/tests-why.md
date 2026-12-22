# `no-mistakes tests why`

Live Cargo explanations use the same Rust dependency paths and fallback reasons as saved Cargo plans.
Live .NET explanations fail when .NET project discovery or evaluation reports
diagnostics, because the explanation response has no separate warning list;
saved plans remain explainable after inspecting their `warnings`.

The explanation traces the dependency path behind a test decision. It helps
reviewers understand why a test was selected or skipped.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-why.md)
