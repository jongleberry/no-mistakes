---
section: test-plans
---

### Jest options that are assigned to the config are read

`tests plan jest` dropped an option that a config sets after its object is built,
such as `config.testMatch = ["**/*.check.ts"]`, without a warning. The plan then
looked for the default test names and could select nothing. It now reads a plain
assignment to the exported config, also for `testRegex`, `rootDir`, `roots`,
`projects`, `testPathIgnorePatterns` and the setup files. The
[saved example](../../fixtures/test-plan/jest-test-match-assigned) has one.

An assignment that may not run, such as one in an `if`, selects every file in the
project's `roots` and gives the warning for an unresolved config, so a plan with
`unresolvedConfig: error` can now fail. Write the option in the config object.
