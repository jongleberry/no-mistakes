# `no-empty-or-comments-only-files`

## Why and when

Use this rule when every tracked source or documentation file should have a
real purpose instead of acting as a placeholder or hidden marker.

## What it catches

It reports empty files and files whose selected language syntax contains only
comments or whitespace. TypeScript triple-slash references and Rust doc comments
count as content. Removing a declaration file containing only
`/// <reference types="widget/client" />` can drop types from the project.
Removing a module containing only `//! Usage` discards its generated documentation. A byte order mark is not content. A Python docstring is
a statement, so it is content.

Comments are recognized in JavaScript, TypeScript, SQL, Rust, CSS, SCSS,
Markdown, HTML, Python, shell (`.sh`, `.bash`) and YAML. A file of any other
type is reported only when it is empty.

## Valid example

A file containing one meaningful declaration or Markdown paragraph passes.

```ts
export const ready = true;
```

## Counterexample

A placeholder file containing only `// TODO`.

```ts
// TODO
```

## Related rules

[`agents-md-max-size`](agents-md-max-size.md) constrains instruction-file size;
[`required-local-docs`](required-local-docs.md) requires meaningful local docs.

Bans tracked files that contain no executable or meaningful content.

Counterexample: a placeholder file containing only `// TODO`.

Compliant example: a README with project-specific notes, or a source file with
an exported placeholder implementation that callers can import and test.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-empty-or-comments-only-files.md).
