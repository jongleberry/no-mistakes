# `container-image-policy`

## Why and when

Enforces container image registry allowlists and optional `@sha256:<64-hex>`
digest pinning across GitHub Actions workflows under `.github/workflows/`,
composite actions under `.github/actions/**/action.{yml,yaml}`, and
configured Dockerfiles. Enable it when repositories must pull container images
only from approved registries and pin immutable digests across both CI and
container builds.

## Configuration

The rule is opt-in (off by default) and configured under `rules:` in
`.no-mistakes.yml`:

```yaml
rules:
  - rule: container-image-policy
    scope: repository
    options:
      allowedRegistries:
        - ghcr.io/acme/
        - gcr.io/distroless/
      requireDigest: true
      allowedExpressions:
        - "${{ matrix.approved_image }}"
      excludePaths:
        - "docker/excluded/**"
```

### Options

| Option               | Type                                                        | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `allowedRegistries`  | `string[]` (required)                                       | Non-empty list of allowed registry or repository prefixes (for example `ghcr.io/`, `ghcr.io/acme/`, `gcr.io/distroless/`, or `docker.io`). Matching respects path and host boundaries so `ghcr.io` never matches `ghcr.io.evil.com/...`. Docker Hub shorthand without an explicit host is canonicalized to `docker.io/library/<image>` (single segment) or `docker.io/<org>/<repo>` (multiple segments without a registry host), and `index.docker.io` is normalized to `docker.io`. |
| `requireDigest`      | `boolean` (default `false`)                                 | When `true`, every checked image reference must include an `@sha256:<64-hex>` digest.                                                                                                                                                                                                                                                                                                                                                                                                |
| `allowedExpressions` | `string[]` (default `[]`)                                   | Exact `${{ ... }}` workflow image expressions allowed without static registry or digest verification. Any other `${{ ... }}` image expression follows `options.unanalyzable`.                                                                                                                                                                                                                                                                                                        |
| `dockerfileGlobs`    | `string[]` (default `["**/Dockerfile", "**/Dockerfile.*"]`) | Repository-relative globs selecting discovered Dockerfiles to parse and check. The default selection skips companion `.dockerignore` files. A leading `./` is optional. Pass `[]` to skip Dockerfiles.                                                                                                                                                                                                                                                                               |
| `excludePaths`       | `string[]` (default `[]`)                                   | Repository-relative globs excluded from container image policy checks.                                                                                                                                                                                                                                                                                                                                                                                                               |

Omit `dockerfileGlobs` to use the default Dockerfile discovery, which skips
companion `.dockerignore` files. Set it only when you need a custom selection.

The shared `scope`, `include`, `exclude`, and `options.unanalyzable`
(`report` | `advise` | `ignore`, default `report`) settings also apply.

## What it catches

- GitHub Actions workflow (`.github/workflows/*.{yml,yaml}`:
  `jobs.<id>.container`, `jobs.<id>.container.image`,
  `jobs.<id>.services.<service>`, `jobs.<id>.services.<service>.image`,
  `jobs.<id>.uses: docker://...`, and
  `steps[*].uses: docker://...`, including `parallel` steps) and composite
  action (`.github/actions/**/action.{yml,yaml}`:
  `runs.steps[*].uses: docker://...`) image references outside
  `allowedRegistries` or missing `@sha256:` digests when `requireDigest: true`.
- The Dockerfile grammar checks image references in `FROM` and literal
  `COPY --from`, including qualified external references under `ONBUILD`.
  `RUN --mount=...,from=<image>` image references are not currently inspected
  (tracked in `#5885`). The rule expands static `ARG` defaults in `FROM`. It skips `FROM scratch`,
  internal stage names, and signed 64-bit stage indices. `FROM` can refer to
  earlier stages, and regular `COPY --from` can refer to any stage in the file.
- An active Dockerfile `syntax` directive selects a frontend image that must
  also satisfy the image policy. Directive recognition accepts Unicode
  whitespace after the comment prefix, as supported by BuildKit 0.27 and later.
  The rule checks the initial directives directly because the grammar
  represents them as comments.
- When enabled, `no-mistakes-config` reports explicit `dockerfileGlobs` entries
  that match no tracked files. The default selectors are optional.
- `options.unanalyzable` controls diagnostics for unreadable files, malformed
  syntax, traversal or diagnostic budget exhaustion, unsupported YAML image types, unlisted
  workflow expressions, and unresolved Dockerfile arguments. It also applies
  to variable-based `COPY --from`, bare `ONBUILD COPY --from` sources that may
  be downstream stage names, external frontend semantics, and non-default
  escape directives. Quote numeric YAML image names to specify their exact
  spelling. Build arguments and frontend overrides supplied outside the file
  are outside this static check. Aliased YAML images and repeated Dockerfile
  references have separate diagnostic budgets for failures, advisories, and
  suppressed rows. A confirmed unsuppressed violation that exceeds the
  Dockerfile or aliased-image diagnostic budget stays in the failure channel. After the
  suppression audit reaches its detail budget, it records a compact match for
  each additional directive that suppressed a finding.

## Counterexample

```yaml
# .github/workflows/ci.yml
name: CI
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    container:
      image: ghcr.io/acme/ci:latest
    services:
      cache:
        image: redis:7
    steps:
      - uses: docker://alpine:3.20
```

## Valid example

```yaml
# .github/workflows/ci.yml
name: CI
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    container: ghcr.io/acme/ci:1.0@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    services:
      db:
        image: ghcr.io/acme/postgres:16@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    steps:
      - uses: docker://gcr.io/distroless/static@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
  matrix-build:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        approved_image:
          - ghcr.io/acme/ci:1.0@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    container: ${{ matrix.approved_image }}
    steps:
      - run: echo ok
```

```dockerfile
# Dockerfile
ARG BASE=ghcr.io/acme/node:22@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
FROM ${BASE} AS builder
RUN echo build

FROM scratch AS final
COPY --from=builder /app /app
```

## Fix

- Switch disallowed image references to a repository matching
  `allowedRegistries`.
- Pin mutable tags with their immutable `@sha256:<64-hex>` digest when
  `requireDigest: true`.
- Give Dockerfile `ARG` variables static defaults (or pass an explicit image
  reference) and allowlist approved `${{ ... }}` workflow expressions in
  `allowedExpressions`.

## Suppression

Use `no-mistakes-disable-file container-image-policy` for a workflow, composite
action, or Dockerfile, or `no-mistakes-disable-line` /
`no-mistakes-disable-next-line` on the offending line:

```dockerfile
# no-mistakes-disable-next-line container-image-policy: approved exception
FROM ubuntu:24.04
```

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Related rules

- [`github-actions-pinned-hash`](github-actions-pinned-hash.md)
- `github-actions-docker-host-ports`
