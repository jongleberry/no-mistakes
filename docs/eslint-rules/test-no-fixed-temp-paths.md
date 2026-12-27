<!-- cspell:ignore realpath -->
# `no-mistakes/test-no-fixed-temp-paths`

## Why

A test that writes to a fixed temporary path can collide with another worker
or reuse files from an earlier run. A unique directory gives each test
execution its own files.

Bun hoists `vi.mock` and `jest.mock` from `bun:test`. A top-level `mock.module("node:fs", factory)`
takes effect in source order, so a fixed path used before registration still produces a
finding.

## What it catches

The rule reports fixed paths under `/tmp/` or `/var/tmp/` only when they reach
Node filesystem or process calls. It checks path arguments to `fs` and
`fs/promises` functions, and commands, argument lists and `cwd` options passed
to `child_process` spawn/exec functions. Data, expected values, environment
strings and mocked object-store keys are not filesystem paths merely because
they contain `/tmp/`.

Paths can be string literals, untagged expression-free templates, or static
Node `path.join` / `path.resolve` results. The rule follows chains of stable
local `const` aliases for sink arguments and for the root of a join or resolve call.
The segments after the root must be literal strings, with at least one
non-empty segment.

A file that mocks `fs`, `node:fs`, `fs/promises`, or `node:fs/promises` through
Vitest's `vi.mock` or Jest's `jest.mock` is exempt, even if the mock call follows
the filesystem use. `jest.mock` also drops an `unanalyzable` report for a
call whose filesystem binding is not static, because Jest replaces `require()`.
`vi.mock` does not replace `require()`, so
`const loaded = require(spec); loaded.writeFileSync("/tmp/a.txt", "a")` still
reports `unanalyzable` beside `vi.mock("node:fs")`, and
`require("node:fs").writeFileSync("/tmp/b.txt", "b")` still reports the fixed
path. A shadowed const such as `const fs = require("node:fs"); const alias = fs; { const fs = alias; fs.writeFileSync("/tmp/result", "") }` still reports beside `vi.mock("node:fs")`. `import fs = require("node:fs")` does too. An ordinary `import fs from "node:fs"` stays exempt. That advisory includes `access`,
`chmod`, `readdir`, and `createWriteStream` on an unresolved `fs` binding,
and `execFile`, `spawn`, and `exec`, including their `Sync` forms, on an
unresolved binding. An unrelated member stays quiet.

## Disallowed

```ts
// example.test.ts
import { tmpdir } from "node:os";
import { join } from "node:path";
import { writeFile } from "node:fs/promises";

await writeFile("/tmp/example.json", "{}");
await writeFile(join(tmpdir(), "example.json"), "{}");

const root = "/var/tmp/example";
await writeFile(join(root, "result.json"), "{}");
```

The rule resolves named, default, and namespace imports from Node's built-in
modules, along with static CommonJS requires, TypeScript import-equals
declarations, and simple local `const` aliases. It uses lexical scope to
resolve the bindings.

## Allowed

Use `mkdtemp`, `mkdtempSync`, `mkdtempDisposable`, or `mkdtempDisposableSync`
for a unique directory. Prefixes passed directly or through local `const`
aliases are allowed. Disposable variants also support `using` /
`await using` declarations when the runtime supports them.

```ts
// example.test.ts
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mkdtemp, rm, writeFile } from "node:fs/promises";

const directory = await mkdtemp(join(tmpdir(), "example-"));
try {
  await writeFile(join(directory, "result.json"), "{}");
} finally {
  await rm(directory, { recursive: true, force: true });
}
```

Disposable cleanup also works with a constant prefix.

```ts
// example.test.ts
import { mkdtempDisposableSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const prefix = join(tmpdir(), "example-");
using directory = mkdtempDisposableSync(prefix);
```

## Limits

- Concatenation such as `tmpdir() + "/result.json"`, templates with
  interpolations, and `new URL("file:///tmp/result.json")` fall outside the check.
- The rule leaves shell syntax, runtime path segments, and paths
  from helper functions, mutable bindings, or imports unanalyzed.
- In a checked argument position, any literal beginning with `/tmp/` or
  `/var/tmp/` can produce a finding, including non-path text passed in a
  process argument.
- Only `vi.mock` and `jest.mock` trigger the file-wide mock exemption.
  `vi.doMock` and `jest.doMock` leave filesystem calls subject to the check.
  The exemption covers tests that later restore real filesystem methods.
  A call reached through `require()` stays subject to the check when the file
  uses `vi.mock`, and stays exempt when it uses `jest.mock`.

## Related rules

- [`test-no-shared-state`](test-no-shared-state.md) identifies shared mutable
  state that can make tests order-dependent.

The `realpath.native` and `realpathSync.native` methods can produce an advisory when reached through an unresolved filesystem binding.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-fixed-temp-paths.md)
