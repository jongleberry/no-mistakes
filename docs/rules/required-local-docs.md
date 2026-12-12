# `required-local-docs`

Requires documentation beside configured code directories.

Counterexample: `agents/email/index.mts` without `agents/email/README.md`.

## Why and when

Use this rule when each code directory needs a nearby README explaining its
ownership, entrypoint, or agent workflow.

## What it catches/requires

Each first-level directory under a root that contains a matching code file
anywhere beneath it must contain `requiredFile` directly in that directory.
Nested directories do not each need their own copy. `codeExtensions`
determines which files make a directory relevant. Roots are
normalized before the scan: `./`, empty segments, and in-repo `..` collapse,
so `services/../agents` is `agents`. A root that leaves the repository, such
as `..`, is one finding on the config file at line 1
(`..: configured root escapes the repository`). The parent directory is not
scanned.

## Valid example

```text
agents/email/index.mts
agents/email/README.md
```

## Counterexample

```text
agents/email/index.mts
```

## Related rules

[`required-doc-section`](required-doc-section.md) enforces headings inside
existing Markdown; [`require-files-in-subdirs`](require-files-in-subdirs.md)
can require several files per directory.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/required-local-docs.md).
