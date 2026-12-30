# no-runner-test-plan

`tests plan` in a project whose configuration declares no runner. Filename-shaped
test files exist, but no runner is configured. `jest-only.no-mistakes.yml`
configures Jest without a Vitest runner config, so Vitest filename fallback can
still select the test.

Exit code: 0
