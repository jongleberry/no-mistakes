# `no-mistakes rsc-callers`

Find the server components and pages that transitively import a component
through React Server Component (RSC) boundaries.

Each caller is classified as a `page` (an App Router routing file such as
`page`, `route`, `layout`, `template`, `default`, `loading`, `error`, or
`not-found`) or a `component`, with its `environment` (`server`/`unknown`) and
import `depth` from the target. The page classification is a filename heuristic.

A component that exists but is imported nowhere yields an empty `callers` list;
a non-existent component path is an error.

## Limitation

Classification is by directive only. A file with no `"use client"`/`"use server"`
directive is treated as a server component (the App Router default), so
non-RSC importers without a directive — unit tests, stories, or helper modules
outside the App Router — are reported as `environment: unknown` callers. Scope
the result to the App Router (e.g. with `--root app`) or filter test/story files
out of the output when that matters.

Node API: `rscCallers(options)`.
