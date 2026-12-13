# `no-mistakes/test-no-config-mirror-assertion`

<!-- cspell:ignore chdir -->

## Fix

Choose one of:

1. **Delete the mirror test** when the configuration file is already its own
   source of truth.
2. **Replace it with a static rule** (for example, a dedicated `no-mistakes`
   workflow or structured-config policy rule) if the invariant must hold across
   files.
3. **Assert a cross-file invariant** against a second source of truth instead
   of hardcoding literals from one config file.

A test can read a file it wrote through an equivalent path. The rule resolves
working-directory paths and test-file-relative paths to the same identity.
For file URLs, it compares the decoded filesystem path.
A read helper follows the binding used by the path expression, including when a
parameter has the same name as another binding. A destructuring assignment
can replace a previously read value. The rule preserves a self-default only
when a null-prototype object literal proves the property is absent.

A static shell command passed to `exec` or `execSync` can exempt its script
when it uses the default shell, `/bin/sh`, or `/bin/bash`.
Node selects the default shell for both `shell: true` and `shell: false`.
For example, `execSync('node "scripts/check service.js"')` exempts the quoted
script path. Convert a `URL` to a filesystem string with `fileURLToPath`
before interpolating it into a shell command. For argument-vector calls, the rule recognizes an explicit
executable path, the module passed to a `fork` with default or empty Node flags,
or the script position for `node`, `bash`, or `sh`. `spawn` and `execFile`
need direct arguments with shell mode disabled to establish exact path
boundaries. Node ignores the `shell` option for `fork`. A known child `cwd`
anchors relative script paths.
An omitted `cwd`, literal `null`, or the global `undefined` value uses the lint
working directory. An unproved child directory leaves the mirror finding in
place. Commands with backslashes, shell substitutions, or operators require
an argument-vector call such as `execFileSync` to prove the exemption.

## Options

The rule is disabled by default in both presets. Configure it with `"warn"` for
advisory mode or `"error"` to fail lint:

```js
const noMistakes = require("eslint-plugin-no-mistakes");

module.exports = [
  {
    files: ["**/*.test.*", "**/*.spec.*"],
    plugins: { "no-mistakes": noMistakes },
    rules: {
      "no-mistakes/test-no-config-mirror-assertion": [
        "warn",
        {
          fixtureDirs: ["fixtures", "__fixtures__", "test-cases"],
          parsers: [{ module: "toml", name: "parse" }],
        },
      ],
    },
  },
];
```

- `fixtureDirs` (`string[]`, optional) replaces the default
  `["fixtures", "__fixtures__", "test-cases"]` directory segment list exempted
  as test fixtures.
- `parsers` (`{ module: string; name: string }[]`, optional) adds imported
  parser functions treated like `JSON.parse` and `yaml.parse`. Each entry sets
  `module` (the exact import specifier) and `name` (the imported export name,
  or `"default"` for a default-exported parser function).

## Suppression

Because some literal guards (such as security settings in GitHub Actions
workflows) are kept intentionally, this rule supports `no-mistakes-disable-*`
directives **with a required reason** after `--`. Directives without a nonempty
reason do not suppress findings.

```ts
// ci-security.test.ts
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

it("keeps persist-credentials disabled", () => {
  const text = readFileSync(".github/workflows/ci.yml", "utf8");
  // no-mistakes-disable-next-line test-no-config-mirror-assertion -- required workflow security guard
  expect(text).toContain("persist-credentials: false");
});
```

`no-mistakes-disable-line` on the assertion line, `no-mistakes-disable-next-line`
on the read declaration or assertion, and top-of-file `no-mistakes-disable-file`
all require a nonempty `-- <reason>`.
