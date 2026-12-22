# `no-mistakes tests why`

Live Cargo explanations use the same Rust dependency paths and fallback reasons as saved Cargo plans.
Live .NET explanations keep a path they found and name on it any project that
failed to load. With no path, a failed project could hold it, so they fail
instead of answering "no path".

The explanation traces the dependency path behind a test decision. It helps
reviewers understand why a test was selected or skipped.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-why.md)
