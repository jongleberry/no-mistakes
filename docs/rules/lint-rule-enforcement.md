# `lint-rule-enforcement`

This opt-in check verifies that required JavaScript and TypeScript lint rules
are configured at error for every selected file and have no local suppression.
Use it when an analyzer depends on a language feature being banned by lint.

```yaml
rules:
  - rule: lint-rule-enforcement
    scope: repository
    include: ["src/**"]
    options:
      linter: oxlint
      configFile: .oxlintrc.json
      requiredRules: [no-var]
```

For example, `{"rules":{"no-var":"error"}}` proves the configured ban for a
selected file with ordinary source comments. A matching override of
`"no-var": "warn"`, a file-level `/* eslint-disable no-var */`, or a
line-level `// oxlint-disable-next-line no-var` leaves it unproven. Enable the
rule at error in the selected configuration and remove the directive. Rewrite
a `var` declaration as `const` or `let` according to whether it is reassigned.

Run the chosen linter as a blocking check over the same files with the selected
`--config`. Keep its CLI severity flags and ignore settings consistent with
this scope. The analyzer checks the configuration and source directives.

The supported static subset is:

- Oxlint JSON/JSONC with literal rule maps, ordered relative extends without
  inherited overrides, and ordered local `files` overrides relative to the
  selected config directory.
- ESLint flat config with a literal default-exported array of objects containing
  `rules`, optional `files` and optional `name`. The parser rejects imports,
  spreads, calls, `ignores`, and `extends`. Additional file extensions need
  an extension-selecting pattern such as `src/*.ts`.
- Path-qualified literal file names and simple slash-separated `*` or `**`
  globs. Config paths and extended files must stay within the repository.
- Explicit default-option settings for `no-var`, `no-redeclare`,
  `prefer-const`, `no-extend-native`, `no-proto`, `no-eval`, `no-new-func`,
  `no-with`, and `prefer-object-spread`. Numeric and string error severities
  and single-element severity arrays are accepted.

A finding identifies the source file and line, the lint ID in `target`, and
the lint configuration file in `import`. Unreadable configuration, unknown
settings, and ambiguous directives leave the proof unavailable. The check is
available through the CLI and the async Node check API.

Suppress the finding with `no-mistakes-disable-file lint-rule-enforcement`,
`no-mistakes-disable-line lint-rule-enforcement`, or
`no-mistakes-disable-next-line lint-rule-enforcement`. Suppressing a diagnostic
does not supply the proof.
