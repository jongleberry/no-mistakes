# First run

Start at the repository root. The npm packages support Apple silicon Macs,
Windows x64, and Linux x64 or arm64 with glibc 2.35 or newer. Elsewhere,
install with `cargo install no-mistakes` and run the commands starting at
`no-mistakes`, omitting the npm prefix.

With Node.js and npm on PATH, for a one-off run,
including in Python and Rust repositories, npm can install the CLI in its
cache without adding a project dependency. Run `npm view no-mistakes version`
to find the current release. Replace `<version>` with the same exact version
locally and in CI. If npm reports no matching version before a date, choose a
release old enough for the project's minimum release age or wait for the
pinned version to qualify.

Before the first check or graph query, look for committed third-party assets
such as Swagger UI and minified scripts. Check every directory with the same
name before adding it to `filesystem.skipDirectories`. A name matches at any
depth. If it also matches first-party code, narrow the exclusion with
`filesystem.skipFiles`. See [Vendored files](docs/configuration/filesystem.md#vendored-files)
for examples and signs that bundles are slowing analysis.

If the repository has no [configuration](docs/configuration/README.md), create
`.no-mistakes.yaml`. Otherwise add the rule to the existing configuration.
For example, this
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
npm exec --yes --package=no-mistakes@<version> -- no-mistakes check --format json
```

Keep the prefix through `--` for other commands in the skill. If the project
tracks dev dependencies, install the selected version with
`npm install --save-dev --save-exact no-mistakes@<version>` or
`pnpm add -DwE no-mistakes@<version>` at a pnpm workspace root. Commit the manifest and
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
  run: npm exec --yes --package=no-mistakes@<version> -- no-mistakes check --format json
```

For a locked installation, use the project's local command after the frozen
install. Keep baseline writes out of CI so growth fails the job.
