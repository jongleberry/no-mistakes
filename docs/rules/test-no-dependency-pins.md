# `test-no-dependency-pins`

Forbids exact dependency-version assertions in tests. Tests that pin a
package-manifest dependency, parsed dependency-map value, GitHub Action ref,
tool version, release URL, release asset, tool log line, container image tag or
digest, setup-action runtime version, versioned Homebrew formula, or versioned
runner label break when the real pin is bumped and hide the fact that the
assertion is too specific.

Default include matches the supported test-file pattern: files under `__tests__/` and
`*.test.{mts,ts,tsx,mjs,js,cts,cjs}` (including `*.mock.test.*`). Override
with `include` globs or replace the default pin regexes with `patterns`.

Counterexample: a test asserts a concrete dependency entry read from
`package.json`, compares a `dependencies` or `devDependencies` property to a
concrete version, or asserts `uses: actions/checkout@v6.0.2`,
`NODE_VERSION: '20.11.0'`, `releases/download/v1.2.3`,
`no-mistakes-v0.44.0-x86_64-apple-darwin.tar.gz`, `RUN v1.2.3`,
`image: redis:7.4-alpine`, `node-version: '26'`, `brew install postgresql@18`,
or `runs-on: ubuntu-24.04-arm`.

```ts
expect(readFileSync('package.json', 'utf8')).toContain('"no-mistakes": "0.53.2"')
expect(packageJson.devDependencies?.['no-mistakes']).toBe('^0.53.2')
expect(workflow).toContain('uses: actions/checkout@v6.0.2')
expect(env).toContain("NODE_VERSION: '20.11.0'")
expect(script).toContain('releases/download/v1.2.3')
expect(compose).toContain('image: redis:7.4-alpine')
expect(workflow).toContain("node-version: '26'")
expect(script).toContain('brew install postgresql@18')
expect(workflow).toContain('runs-on: ubuntu-24.04-arm')
```

## Why and when

Use this rule when tests assert generated workflows, installers, or release
metadata that changes independently of the behavior under test.

## What it catches/requires

Selected test files must not assert exact package-manifest dependency,
dependency-map, action, tool, release URL, asset, or log version strings matched
by the configured pin patterns. Manifest matching is deliberately limited to
same-line `readFileSync('package.json', ...)` or `readRepoFile('package.json')`
assertions containing a quoted entry with a bare version, caret range, or tilde
range; fixture paths and entries named `version` are not matched. Because
raw text assertions do not preserve the entry's manifest section, suppress an
intentional metadata version assertion locally. Raw reads may use `toString()`
or `trim()` before `toContain`, `toBe`, `toEqual`, or `toStrictEqual`. Parsed matching is limited to
`dependencies`, `devDependencies`, `optionalDependencies`, and
`peerDependencies` property or bracket access followed, aside from JavaScript
trivia, by `toBe`, `toEqual`, or `toStrictEqual`, including computed identifier or member keys,
or dependency-valued `toHaveProperty` assertions. It supports non-null
assertions, multiline assertions (including `expect.soft` and `expect.poll`),
the transparent `resolves` modifier,
sync or async expression callbacks and single-return block callbacks passed to `expect.poll`,
simple identifier or member-path `as` casts, extra parenthesized wrappers,
optional string-literal assertion messages, explicit equality, compound
comparator, OR, or hyphen ranges, and versioned `npm:` or `workspace:` specs.
Parsed object, property, and computed-key identifiers support ECMAScript Unicode identifiers.
Computed dependency keys are limited to identifiers and member paths; calls,
concatenations, nested bracket expressions, array-form property paths, and
computed expected-version strings are not matched. Negated assertions and
malformed version prefixes are not matched.

## Valid example

```ts
// pin.test.ts
expect(workflow).toContain("uses: actions/checkout@");
```

## Counterexample

```ts
// pin.test.ts
expect(workflow).toContain("uses: actions/checkout@v6.0.2");
```

## Related rules

[`version-pin-consistency`](version-pin-consistency.md) checks that a source pin
and its anchors agree; [`test-email-domain-policy`](test-email-domain-policy.md)
keeps test fixtures synthetic.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-dependency-pins.md).
