# `entrypoint-effect-barrier`

Flag an effect call reachable from a configured request-handler entrypoint
without passing through a configured barrier function. The rule uses prepared
TypeScript/JavaScript facts and the canonical call graph. It analyzes only the
entrypoint globs, effect kinds, and barrier selectors in configuration.

## Options

```yaml
effects:
  postgres:
    targets:
      - { module: '@app/data/users', export: readUser }
rules:
  - rule: entrypoint-effect-barrier
    scope: repository
    options:
      entrypoints: [src/handlers/**/*.mts]
      effects: [postgres]
      barriers:
        - { module: '@app/data/cache', export: cached }
      allow:
        - { file: src/handlers/account.mts, callee: readUser, function: accountHandler }
```

- `entrypoints` (required): repository glob patterns for handler files. Every exported
  callable in a matched file is an entrypoint root, as is module evaluation
  for route registrations made at module scope.
- `effects` (required): names of top-level `effects` families. Use the same
  effect target configuration as other effect rules.
- `barriers` (required): exact `module` and `export` pairs. Each selector must
  resolve to a repository callable. Only paths through that export are protected.
  A direct call to a sibling helper or to the same loader remains in scope.
- `allow` (optional): reviewed call sites. Entries use repository-relative
  `file` plus optional `callee`, enclosing `function`, and `line`, as in
  `query-reached-per-item`.

## Defaults

The rule is opt-in. TypeScript and JavaScript are analyzed through the shared call graph; other languages are outside this rule. There is no default entrypoint, effect, barrier, or allowance.

## Effort

Lowering effort does not relax the proof required for a finding: only a resolved call path to a configured effect is reported.

## Fix

Prefer routing the handler or helper through the configured barrier when the
read is cacheable. Keep a personalized or otherwise deliberate direct read as
an `allow` entry at the exact effect call site. A finding already gives the
handler and call path needed to decide which layer should change.

## Suppression

`no-mistakes-disable-line` and `no-mistakes-disable-next-line` suppress a
finding at the effect call site, and `no-mistakes-disable-file` suppresses the
rule for a file. Prefer `allow` for a permanent reviewed exception: unused
entries participate in the standard unused-allowance audit.

## Limitations

The TypeScript/JavaScript graph must resolve the call path. Opaque dynamic
dispatch has no proven effect path and is not reported. A parse failure in a
reached helper makes the check incomplete even if no effect resolves.

## Related

- [`query-reached-per-item`](query-reached-per-item.md) finds repeated
  single-item effect calls rather than missing request-path barriers.
