<!-- cspell:ignore strconv -->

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

### Options and defaults

| Option | Type | Meaning |
| --- | --- | --- |
| `allowedRegistries` | `string[]` (required) | Non-empty list of allowed registry or repository prefixes (for example `ghcr.io/`, `ghcr.io/acme/`, `gcr.io/distroless/`, or `docker.io`). Matching respects path and host boundaries so `ghcr.io` never matches `ghcr.io.evil.com/...`. Docker Hub shorthand without an explicit host is canonicalized to `docker.io/library/<image>` (single segment) or `docker.io/<org>/<repo>` (multiple segments without a registry host), and `index.docker.io` is normalized to `docker.io`. |
| `requireDigest` | `boolean` (default `false`) | When `true`, every checked image reference must include an `@sha256:<64-hex>` digest. |
| `allowedExpressions` | `string[]` (default `[]`) | Exact `${{ ... }}` workflow image expressions allowed without static registry or digest verification. Any other `${{ ... }}` image expression follows `options.unanalyzable`. |
| `dockerfileGlobs` | `string[]` (default `["**/Dockerfile", "**/Dockerfile.*"]`) | Repository-relative globs selecting discovered Dockerfiles to parse and check. The default selection skips companion `.dockerignore` files. A leading `./` is optional. Pass `[]` to skip Dockerfiles. |
| `excludePaths` | `string[]` (default `[]`) | Repository-relative globs excluded from container image policy checks. |

Omit `dockerfileGlobs` to use the default Dockerfile discovery, which skips
companion `.dockerignore` files. Set it only when you need a custom selection.

The shared `scope`, `include`, `exclude`, and `options.unanalyzable`
(`report` | `advise` | `ignore`, default `report`) settings also apply.

## What it catches

- GitHub Actions workflow (`.github/workflows/*.{yml,yaml}`:
  `jobs.<id>.container`, `jobs.<id>.container.image`,
  `jobs.<id>.services.<service>`, `jobs.<id>.services.<service>.image`,
  `jobs.<id>.uses: docker://...`, and
  `steps[*].uses: docker://...`, including `parallel` steps) and action
  (`.github/actions/**/action.{yml,yaml}`:
  `runs.steps[*].uses: docker://...` and the `runs.image: docker://...` of a
  Docker action) image references outside `allowedRegistries` or missing
  `@sha256:` digests when `requireDigest: true`. A `runs.image` that names a
  Dockerfile is not an image reference.
- The image operands of `docker run`, `docker create`, and `docker pull` in
  POSIX-shell `run:` steps, including steps in `parallel` groups, scripts fed
  to a shell on standard input, and shell commands nested in another shell.
  When a nested script argument or text fed to a shell as input or a script
  file contains a shell expansion, the calling shell expands it before the
  nested shell starts; the rule does not interpret that unexpanded text as the
  child script and instead follows `options.unanalyzable`. Unread nested text
  is reported only when it contains lowercase `docker`; unread text without
  that exact lowercase word is not tied to Docker image use.
  Standard input is treated as a script only when the verified executable
  consumes it; text merely printed by a command such as `printf` is not. Input
  reaches a command inside `docker` or `podman exec` or `run` only in
  interactive mode. Text that passes through an unverified intermediate pipeline
  transformation is uncertain; transparent `cat` and `tee` stages do not break
  the connection.
  Option values such as `--name cache` and `-v input:/data` are not images, an
  unknown option form follows `options.unanalyzable`, `docker compose`
  is not Docker Engine image use, and words after the image are its command.
  A verified `timeout` or `gtimeout` launcher still reaches the Docker command
  it starts, while the timeout makes a wrapped build's completion uncertain.
  Help-only Docker invocations produce no image use, build, removal, or nested
  execution facts.
  A visible shell function named `docker` makes a plain `docker` invocation
  follow `options.unanalyzable`; `command docker` or an explicit executable
  path still names the Docker CLI.
  A readable non-shell `--entrypoint` receives those words as arguments rather
  than shell commands. A shell entrypoint makes them shell arguments, so a
  `-c` script is scanned unless a no-exec option makes it syntax-only, and a
  shell with no script or command reads interactive standard input. An empty
  entrypoint leaves the positional executable in use. An entrypoint written
  through a shell expansion or workflow expression is unreadable because it
  decides how the remaining words are interpreted, so it follows
  `options.unanalyzable` rather than treating argument data as shell code.
  Simple `$NAME` and `${NAME}` references are resolved from literal step, job,
  and workflow `env` values and earlier unconditional literal shell assignments
  in the same script. `${{ env.NAME }}` and `${{ env['NAME'] }}` instead use
  the workflow environment as interpolated before the script started; shell
  assignments do not rewrite them. Direct properties of job-stable contexts
  such as `matrix` can match as one identity, while step outputs and other
  changing or computed expressions cannot. A prefix assignment does not affect
  expansion of that command's own words or persist after it, but the command and a nested shell
  it runs inherit it. Environment assignments read from recognized wrapper
  commands such as `env NAME=value` apply to the wrapped process and nested
  shell scopes in the same way. Their values expand in the calling shell
  before the wrapper runs. Assignments inside a nested shell script are scoped
  to that nested script, and an assignment outside it invalidates the inherited
  value rather than being used as a literal inside it. An assignment value
  that is a workflow expression keeps the original expression, so an exact
  `allowedExpressions` entry still applies. An empty unquoted assignment is a
  real empty value. An assignment in a background command cannot update the
  calling shell and conservatively invalidates the inherited binding. Literal
  shell values are also
  resolved in option positions before the image operand is chosen, including a
  separate `--pull` value; an unquoted expansion whose resolved value does not
  keep exactly one shell word follows `options.unanalyzable`. A quoted
  expansion that cannot be resolved but cannot split may remain opaque in an
  option that does not affect the image, entrypoint, or pull policy; those
  critical options still follow `options.unanalyzable` when dynamic.
  A dynamic override, append assignment, or other possible shell assignment
  invalidates the inherited value. A `for` loop variable does so both in the
  loop and after it. A statically named `printf -v` destination invalidates the
  inherited binding. A readable write to `GITHUB_ENV`, including the multiline
  `NAME<<delimiter` form, invalidates only that name in the workflow and job
  layers of later steps before the step's own `env` is overlaid. The name is
  still readable when its value is dynamic, as in `TAG=$(date +%s)` or a
  grouped multiline write. An unreadable write invalidates the inherited
  environment.
  A literal assignment inside `eval` or a verified `source`/`.` script fed
  from standard input updates the caller's binding after that script when the
  builtin itself runs in the calling shell, while a conditional or unreadable
  one invalidates it. The same assignment in a subshell, pipeline stage,
  substitution, or background command stays inside that child scope.
  Positional uses of those builtins as data do not make a nested shell run in
  the caller. A write that is immediately guarded by `&&` still proves the
  build for the command that continuation runs, though not for later commands
  after the chain. An unresolved or otherwise dynamic reference follows
  `options.unanalyzable`. A tag written earlier in the same job by
  `docker build -t`, `docker buildx build --load -t`, `docker tag`, or
  `docker/build-push-action` with `load: true` is local and stays quiet unless
  the command is `docker pull` or its resolved pull policy is `always`. A
  `build` or `buildx build` output exporter that writes to the Docker image
  store, such as `--output type=docker`, also writes a local tag; an exporter
  that writes files or only pushes does not. `buildx build` without an
  output-producing exporter depends on the selected builder driver, so a later
  otherwise violating use is uncertain just as it is after an unreadable
  exporter. `--check` and a check-only `--call` do not build a local image.
  Only a build or tag write that definitely runs before the use
  grants the exemption,
  except that a write in the same conditional step as the use also counts
  because either both commands run or neither does. A write inside any other
  conditional branch, loop, or uncalled function, or a write in an earlier
  step with a workflow `if` or tolerated failure (`continue-on-error` other
  than literal false), or a write whose failure the shell tolerates through
  `||`, a non-final `&&` operand, negation, or disabled `errexit`, makes the
  use `unanalyzable` when the image would otherwise violate the policy. A
  readable `set -e` restores `errexit`; writes inside a subshell, child shell,
  pipeline stage, substitution, or background command do not change the calling
  shell. A nested shell proves only the failure options written in its own
  invocation. A build inside a command substitution does not prove successful
  image creation.
  A step whose `if` is absent or explicitly `success()` or
  `${{ success() }}` correlates shell failure with step success. A step that
  can run after a failure, such as one with `if: always()` or
  `if: failure()`, cannot rely on an earlier step's build having succeeded.
  Pipeline stages run concurrently, so a build is uncertain for uses in its
  own pipeline. After the pipeline, completion proves the build only when the
  effective shell propagates that stage's failure: a non-final stage needs
  `pipefail`, while the final stage's failure is the pipeline status even
  without it. A removal elsewhere in the same pipeline can race the build, so
  it also prevents certain local presence. `docker image rm` and `docker rmi`
  remove a matching local-image exemption when they definitely run; removal
  options may be interspersed with operands, and an unquoted operand expansion
  that splits into several readable image names removes each one. A
  conditional or unreadable removal makes the presence uncertain. Bulk image
  or system pruning with `--all` also makes local-image presence uncertain
  because containers, filters, and prompting can affect what survives. A command nested under
  `ssh` runs on the remote host with an unread initial environment; only
  bindings inside the remote script are visible there. Neither that remote
  command nor a command inside a `docker` or `podman` container command
  necessarily uses the calling shell's daemon, so their builds never exempt a
  local use. A container process starts from the
  container's unread environment; readable `-e`/`--env` overrides apply inside
  it, including assignments from recognized wrappers such as `env NAME=value`
  between the container operand and its executable. Inside a `parallel` group,
  a build in a sibling branch may finish first
  but cannot be assumed to do so, so it makes the use `unanalyzable`; the
  group's implicit wait makes a completed build
  available to later steps. The exemption applies only when the build and
  use select the same Docker daemon, whether the default or one chosen with
  `--context`, `--host`, `DOCKER_CONTEXT`, or `DOCKER_HOST`. `docker context
  use` changes that default persistently, so default-target image identity
  after one is unknown across later commands and steps; explicit selectors
  still name their target. The Docker configuration location is part of that
  identity. A target unreadable for another reason receives no exemption, but
  an unreadable `GITHUB_ENV` write produces one opaque inherited environment:
  builds and uses that both inherit it with no intervening write that could
  change Docker selection still select one daemon. A readable write naming a
  Docker selector also leaves that value opaque at the same revision. When
  such a write may
  intervene, a violating use is uncertain and follows `options.unanalyzable`
  rather than ordinary registry or digest findings; an image no step built is
  still judged ordinarily. A reference without an explicit tag is the same
  local image as its `:latest` spelling.
- The BuildKit images of `docker/setup-buildx-action` steps: every `image=` in
  `driver-opts` and in the `driver-opts` of `append` nodes. With no `image=`,
  the `docker-container` driver (the default) and the `kubernetes` driver run
  [`moby/buildkit:buildx-stable-1`](https://github.com/docker/buildx/blob/master/driver/bkimage/bkimage.go)
  from Docker Hub, so that default is judged too. On the `kubernetes` driver,
  `rootless` uses the boolean forms of Go's `strconv.ParseBool`; any valid
  `rootless` key selects the `-rootless` default image when no explicit
  `image=` is known, because Buildx makes that choice from the key's presence
  rather than the boolean. A repeated `rootless` key uses its last readable or
  unreadable occurrence. An expression or unreadable boolean follows `options.unanalyzable`
  unless the exact expression is listed in `allowedExpressions`. That
  ambiguity matters only when no explicit `image=` is known. The `docker`,
  `remote`, and `cloud` drivers run no BuildKit image.
  The action also pre-pulls an image for `docker-container`, but it
  [matches only a line that starts with `image=`](https://github.com/docker/setup-buildx-action/blob/master/src/main.ts),
  so a combined line such as `network=host,image=…` still pre-pulls the default.
  The rule does not report that pull: put `image=` on its own line to avoid it.
- The Dockerfile grammar checks image references in `FROM` and literal
  `COPY --from`, including qualified external references under `ONBUILD`.
  It shares Dockerfile parsing and continued shell-command handling (such as
  `[ "$1" = apple ]` in a continued `RUN`) with `docker-build-secrets`.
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
      - run: docker run --rm postgres:18 psql --version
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
      - run: >-
          docker run --rm
          ghcr.io/acme/ci:1.0@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
          echo ok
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
- For a `run:` step image, either pin an allowed reference or build and tag the
  image in an earlier step of the same job before running it. `docker pull`
  always names a registry pull, so a locally built tag does not suppress it.
- Write an image-bearing shell variable as a literal step, job, or workflow
  `env` value, or assign it literally before use in the same shell script. If
  it still cannot be resolved, write the image literally or list the exact
  workflow expression in `allowedExpressions`.
- For a `docker/setup-buildx-action` default BuildKit finding, name an allowed,
  pinned image (mirror BuildKit to an allowed registry, or add `docker.io/moby/`
  to `allowedRegistries`). Under `requireDigest: true`, allowing `docker.io/moby/`
  removes only the registry finding: the pinned `image=` is still needed.

  ```yaml
  - uses: docker/setup-buildx-action@<sha>
    with:
      driver-opts: image=moby/buildkit:buildx-stable-1@sha256:<64-hex-digest>
  ```

  Each appended node needs its own `image=` under its `driver-opts`. With
  `rootless=true` on the `kubernetes` driver, the default is
  `moby/buildkit:buildx-stable-1-rootless`.
- An expression in `driver`, `driver-opts`, or `append` that may name the image
  follows `options.unanalyzable`. Write the value literally, or list the exact
  expression in `allowedExpressions`.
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

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

- [`github-actions-pinned-hash`](github-actions-pinned-hash.md)
- `github-actions-docker-host-ports`

## Stale exceptions

An `allowedExpressions` entry is used when it suppresses an unverifiable image
reference matching the expression exactly. A stale exception is reported as
`unused-allow-entry` when every workflow, composite action, and Dockerfile in
scope was checked successfully, with no scan truncated by a diagnostic or
traversal budget. Set `reportUnusedAllowEntries: report` to fail the check on
stale entries.
