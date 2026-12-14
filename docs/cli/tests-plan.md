# `no-mistakes tests plan`

The plan identifies tests relevant to a change. It records selection reasons and
fallback decisions so reviewers can judge the scope of the proposed run.

A known Playwright match can establish which project owns a file. An
unresolved exclusion keeps broader selections in the plan.

A later spread can replace a Playwright profile and its entire project list.
An explicit profile after that spread restores a known selection.

Swift plans keep helper files in the dependency paths while marking them as
support so class filters can skip them. A static factory such as
`static func testInput() -> String` is a helper. An instance method such as
`func testParsing() throws` can run through XCTest even when the base class
is declared elsewhere.

Playwright planning exits with code 2 when a project depends on a `testDir`
accessor or a dynamic value that discovery cannot resolve. Even a run-all
plan needs a directory to assign tests to the right project.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md)
