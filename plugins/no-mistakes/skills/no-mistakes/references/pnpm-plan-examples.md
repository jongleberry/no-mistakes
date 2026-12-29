# pnpm test plan comparisons

These two saved examples isolate a lockfile change. Run each in a separate
Git repository called `peer` or `leaf`. Commit the base files below, apply
only the described lockfile edit and commit again. Run the commands from
the parent directory. The baseline CLI is 0.109.137. The updated CLI is
built from `f90d571c59`.

## Shared files

`.no-mistakes.yml`

```yaml
tests:
  vitest: {}
test_plan:
  vitest:
    environments:
      pullRequest:
        groups:
          - type: dependencies
rules: []
```

`pnpm-workspace.yaml`

```yaml
packages: [app, sibling]
```

## Declared peer with no test import

`app/adapter.test.ts`

```ts
import "adapter";
```

`app/package.json`

```json
{"name":"app","dependencies":{"adapter":"1.0.0"}}
```

`package.json`

```json
{"name":"root","private":true,"dependencies":{"types":"2.0.0"}}
```

`pnpm-lock.yaml`

```yaml
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      types: {specifier: 2.0.0, version: 2.0.0}
  app:
    dependencies:
      adapter: {specifier: 1.0.0, version: '1.0.0(types@1.0.0)'}
packages:
  adapter@1.0.0:
    peerDependencies: {types: '*'}
  types@1.0.0: {}
  types@2.0.0: {}
snapshots:
  adapter@1.0.0(types@1.0.0):
    dependencies: {types: 1.0.0}
  types@1.0.0: {}
  types@2.0.0: {}
```

For the head, replace both `(types@1.0.0)` suffixes with `(types@2.0.0)`
and the adapter snapshot dependency with `{types: 2.0.0}`. Keep both type
versions and the root pin. Only the adapter test exists, so full-suite
fallback selects it even though no source imports the peer.

## Transitive bump and unrelated sibling pin

`app/leaf.test.ts`

```ts
import "leaf";
```

`app/package.json`

```json
{"name":"app","dependencies":{"parent":"1.0.0"}}
```

`app/parent.test.ts`

```ts
import "parent";
```

`package.json`

```json
{"name":"root","private":true}
```

`pnpm-lock.yaml`

```yaml
lockfileVersion: '9.0'
importers:
  .: {}
  app:
    dependencies:
      parent: {specifier: 1.0.0, version: 1.0.0}
  sibling:
    dependencies:
      leaf: {specifier: 2.0.0, version: 2.0.0}
packages:
  parent@1.0.0: {}
  leaf@1.0.0: {}
  leaf@2.0.0: {}
snapshots:
  parent@1.0.0:
    dependencies: {leaf: 1.0.0}
  leaf@1.0.0: {}
  leaf@2.0.0: {}
```

`sibling/leaf.test.ts`

```ts
import "leaf";
```

`sibling/package.json`

```json
{"name":"sibling","dependencies":{"leaf":"2.0.0"}}
```

For the head, replace both `leaf@1.0.0` keys with `leaf@1.0.1` and
the parent snapshot dependency with `{leaf: 1.0.1}`. Leave the sibling
pin unchanged. The optional hoist search still reaches the app's leaf
import. The sibling resolves a different version.

## Compare selections

On current builds, disable the default 50% [full-suite threshold](tests.md)
to reproduce the **After** rows. Otherwise the planner recommends the full
suite when the peer example selects its only test or the leaf example
selects two of its three tests. That leaves `selected_tests` empty. Omit `--full-suite-threshold off` on the two
historical builds above.

Run once with each CLI on `PATH`. The four output lines below follow the
loop order. They include every selected path, warning and fallback decision.

```sh
for project in peer leaf; do
  for fallback in false true; do
    no-mistakes tests plan vitest --root "$project" --base HEAD~1 --head HEAD \
      --environment pullRequest --global-config-fallback "$fallback" \
      --full-suite-threshold off --format json |
      jq -c '{files:[.selected_tests[].test_file],warnings,fallback_triggered,fallback_reason}'
  done
done
```

### Before

```text
{"files":["app/adapter.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
{"files":["app/adapter.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
{"files":["app/leaf.test.ts","app/parent.test.ts","sibling/leaf.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
{"files":["app/leaf.test.ts","app/parent.test.ts","sibling/leaf.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
```

### After

```text
{"files":[],"warnings":[{"type":"package-dependency-untraceable","message":"`pnpm-lock.yaml` changed `types` without a causal path to a configured test; full-suite selection requires global fallback opt-in","file":"pnpm-lock.yaml"}],"fallback_triggered":false,"fallback_reason":null}
{"files":["app/adapter.test.ts"],"warnings":[{"type":"package-dependency-untraceable","message":"`pnpm-lock.yaml` changed `types` without a causal path to a configured test; full-suite selection requires global fallback opt-in","file":"pnpm-lock.yaml"}],"fallback_triggered":true,"fallback_reason":"`pnpm-lock.yaml` changed transitive dependency `types`; falling back to full test suite"}
{"files":["app/leaf.test.ts","app/parent.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
{"files":["app/leaf.test.ts","app/parent.test.ts"],"warnings":[],"fallback_triggered":false,"fallback_reason":null}
```
