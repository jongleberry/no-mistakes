<!-- cspell:ignore realpath -->
# `no-mistakes/test-no-fixed-temp-paths`

## Options

Enable this opt-in rule with `"no-mistakes/test-no-fixed-temp-paths": "error"`.
It checks `.test` and `.spec` files with JS, TS, JSX, TSX, and their
CommonJS and ESM extensions. It is disabled by default in both presets.

`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
filesystem call whose `fs` binding comes from a non-static `require` reports
`unanalyzable`.

`fs.writeFileSync`, `const { ["writeFileSync" as const]: write } = fs`, and
`(require as NodeRequire)("node:fs")` are the same filesystem binding.
`loaded.promises.writeFile` and `const { promises } = require(spec)` keep an
unresolved `fs` binding through `promises`. `loaded.lstatSync` from that require reports `unanalyzable`, as `statSync` does. A destructured name that is not a
filesystem method, such as `const { test } = require(spec)`, stays quiet. A computed member of a static `fs`, `fs/promises`, `path`, or `os` binding, such as `fs[method]("/tmp/result", "")`, stays silent. A computed destructure of that module, such as `const { [method]: write } = fs`, stays silent too. A computed identifier on a non-static `require(spec)`, such as `loaded[method]` or `const { [method]: write } = require(spec)`, stays silent, while `const { writeFile = fallback }` still reports `unanalyzable`.

## Fix

Create a fresh directory in the test or its per-test setup with `mkdtemp`
or a disposable variant, and build file paths under the returned directory.
Remove the directory during test cleanup.

## Suppression

Use `no-mistakes-disable-next-line` for an intentional fixed path.

```ts
// example.test.ts
import { readFile } from "node:fs/promises";

// no-mistakes-disable-next-line test-no-fixed-temp-paths -- verifies a legacy filesystem contract
await readFile("/tmp/example.json");
```

Use `no-mistakes-disable-line` on the finding line or `no-mistakes-disable-file`
before the first code token to apply a broader suppression.
