# First run

Start at the repository root with Node.js and npm on PATH. For a one-off run,
including in Python and Rust repositories, npm can install the CLI in its
cache without adding a project dependency. Use the same pinned version locally
and in CI. This example uses 0.119.1. If npm reports no matching version
before a date, choose a release old enough for the project's minimum release
age or wait for the pinned version to qualify.

Create `.no-mistakes.yaml` with a rule you want to enforce. For example, this
[workflow policy](rules/workflow-forbidden-events.md) reports workflows that
run on `pull_request_target`. A repository without that trigger should pass.

```yaml
rules:
  - rule: workflow-topology-policy
    scope: repository
    options:
      forbiddenEvents: [pull_request_target]
```

```sh
npm exec --yes --package=no-mistakes@0.119.1 -- no-mistakes check --format json
```

Keep the prefix through `--` for other commands in the skill. If the project
tracks dev dependencies, install with `npm install --save-dev no-mistakes` or
`pnpm add -Dw no-mistakes` at a pnpm workspace root. Commit the manifest and
lockfile. Use `npm exec -- no-mistakes` or `pnpm exec no-mistakes` after
installing dependencies.

Choose [test runner settings](docs/configuration/tests.md) for the project's
actual tests. To adopt a [baseline](docs/configuration/baseline-ratchet.md),
write it locally and commit it with the config. The baseline covers eligible
advisories and analysis gaps. A forbidden workflow event still fails the check.

In an existing GitHub Actions job after checkout and Node setup, run the full
[check](docs/cli/check.md) from the repository root. For the one-off install
above, add this step under `steps`.

```yaml
- name: Check repository policy
  run: npm exec --yes --package=no-mistakes@0.119.1 -- no-mistakes check --format json
```

For a locked installation, use the project's local command after the frozen
install. Keep baseline writes out of CI so growth fails the job.
