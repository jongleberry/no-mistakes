Use `test-no-retries` and `playwright-no-serial` through `no-mistakes check --root <root>
--format json` to detect flaky-test workarounds. Set `testCommands` to the literal
command prefixes that identify tests in workflow scripts. Document a deliberate
exception in `allowlist` with a `path` or `project` and a `reason`. See the
retry rule
and serial rule.
