# `package-json-export-target-prefix`

## Why and when

Check export target prefixes before publishing a Node.js package. A package
can publish with a malformed target that fails when a consumer tries to
import it. This check works before build output exists and without an import
site in the repository.

## What it catches

In selected `package.json` files, direct string targets and string leaves in
subpath and conditional `exports` mappings must start with `./`. Findings
identify the authored key and carry a JSON Pointer in the `target` field.
Boolean and numeric targets at those same positions also produce findings.
A `null` target explicitly blocks an export. Fallback arrays are outside this
check because Node can skip invalid alternatives. Build output, file inclusion
in the package archive, and the rest of Node's resolution rules are outside
the scope of this prefix check.

## Valid example

```json
// package.json
{
  "name": "@example/prepare",
  "exports": {
    ".": {
      "import": "./dist/index.mjs",
      "require": "./dist/index.cjs"
    }
  }
}
```

## Counterexample

```json
// package.json
{
  "name": "@example/prepare",
  "exports": {
    ".": {
      "import": "dist/index.mjs",
      "require": "./dist/index.cjs"
    }
  }
}
```

## Related rules

[`package-json-required-fields`](package-json-required-fields.md) checks
manifest conventions. [Node.js package export requirements](https://nodejs.org/api/packages.html#targets-must-be-relative-urls)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-export-target-prefix.md).
