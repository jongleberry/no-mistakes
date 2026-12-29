# `no-mistakes tests why`

Live Cargo explanations use the same Rust dependency paths and fallback reasons as saved Cargo plans.
A .NET project that failed to load affects an explanation, live or from a saved
plan, only when the test asked about could belong to it: a C# test, or a file
under that project's folder or in its compile items. Such an explanation keeps a
path it found and names the failure on it. With no path, the failed project could
hold one, so the command fails instead of answering "no path". Every other test
is explained as if no project had failed.

A saved full-suite recommendation omits the test details needed to explain
individual selections. The command rejects it with the original reason and asks
for a plan generated with `--full-suite-threshold off --report-size-limit off`.

A source that a live Cargo analysis cannot read is treated the same way. It
cannot disprove a path that was found, but it could hold the missing one.

The explanation traces the dependency path behind a test decision. It helps
reviewers understand why a test was selected or skipped.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-why.md)
