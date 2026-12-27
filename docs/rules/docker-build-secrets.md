<!-- cspell:ignore noglob nohup -->

# `docker-build-secrets`

## Why and when

Secrets passed to `docker build` with `--build-arg`, forwarded in
`docker/build-push-action` `build-args:`, or declared with Dockerfile `ARG` or
`ENV` are baked into image history or layers. Anyone who can pull the image can
inspect `docker history` or the layer filesystem and recover those credentials.
Enable `docker-build-secrets` on Docker-building repositories to catch these
leaks before image build artifacts are created or pushed.

## What it catches

When enabled, `docker-build-secrets` scans:

1. **GitHub Actions `build-args:` steps**: steps whose `uses:` matches
   `options.buildPushActions` (`docker/build-push-action` by default) and pass
   a configured `secretNames` variable or a `${{ secrets.* }}` expression
   (when `reportSecretExpressions: true`). BuildKit `secrets:` entries on the
   same step are allowed and not reported.
2. **CLI `docker build`, `docker buildx build`, and `docker builder build`
   commands**: `--build-arg NAME=...` flags in workflow/composite `run:` blocks
   and local shell scripts invoked by those steps that reference a configured
   `secretNames` entry or a `${{ secrets.* }}` expression. CLI `--secret` flags
   are not reported.
3. **Dockerfiles (`ARG` and `ENV`, including `ONBUILD`)**: instructions
   matched by `options.dockerfileGlobs` (excluding `options.excludePaths`) that
   declare any variable listed in `options.secretNames`. `RUN
   --mount=type=secret,...` mounts are not reported.

A secret that reaches `--build-arg` through a variable, such as
`--build-arg TOKEN=$NPM_TOKEN` under `env: { NPM_TOKEN: ... }`, is the same
leak and is reported, and so is `--build-arg NPM_TOKEN`, which takes the value
from the environment. A literal value, text the shell does not expand, or a
variable bound to a test such as `${{ secrets.NPM_TOKEN != '' }}` is not.
Command wrappers (`env`, `sudo`, `nohup`, `exec`, `time`, `command`, `builtin`,
and `noglob`) share one reader: `env` assignments (`env TOKEN=$NPM_TOKEN docker build --build-arg TOKEN .`)
and removals (`env -u NPM_TOKEN`, `env -i`, `env -`, `exec -c`) apply to bare
`--build-arg NAME`, and `env -a` / `--argv0` consumes its value rather than
treating it as the command. An unread wrapper option or `env -S` command payload
follows `options.unanalyzable`.

A workflow that sets `folder=kit` and then runs `cd "$folder" && sh pack.sh`
can expose a secret in `kit/pack.sh`. The rule follows a single literal
assignment in straight-line shell code, and in an invoked script reached by a
known path it follows a static script-relative folder derived from
`BASH_SOURCE` or `$0` with `dirname`, `cd`, and `pwd` (when `cd` cannot fail
without stopping the command substitution or script). The same applies to a
script named directly, such as `bash "$here/push.sh"`, when `here` is assigned
once at the top level of the script. A directory supplied by an unknown
variable, an argument, another command's output, a conditional assignment, or a
`cd` that can fail without stopping remains unresolved: a later `cd` into it
follows `unanalyzable`, and a script path that names it is not followed. A script
whose path is known is followed even after such a `cd`.

Bash arithmetic can specify a base before a parameter expansion. For example,
`(( 10#$1 > 10#$2 ))` compares decimal values even with leading zeros.
The check continues scanning Docker commands in the script.

A quoted test such as `[ "$1" = apple ]` in a continued `RUN` is shell code.
It leaves later `ARG` and `ENV` declarations visible to the rule.

Secrets written to temporary files and copied via `COPY` are outside this
check's scope.

## Valid example

Pass build secrets through BuildKit secret mounts (`with.secrets:` on
`docker/build-push-action`, `--secret id=NAME,env=NAME` in CLI builds, and
`RUN --mount=type=secret,id=NAME` in Dockerfiles), while keeping non-secret
build arguments such as `NODE_ENV`:

```yaml
# .github/workflows/ci.yml
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: docker/build-push-action@v6
        with:
          build-args: |
            NODE_ENV=production
          secrets: |
            SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }}
      - env:
          SENTRY_AUTH_TOKEN: ${{ secrets.SENTRY_AUTH_TOKEN }}
        run: docker build --build-arg NODE_ENV=production --secret id=SENTRY_AUTH_TOKEN,env=SENTRY_AUTH_TOKEN .
```

```dockerfile
FROM node:22
ARG NODE_ENV=production
RUN --mount=type=secret,id=SENTRY_AUTH_TOKEN test -s /run/secrets/SENTRY_AUTH_TOKEN
```

## Counterexample

Passing `SENTRY_AUTH_TOKEN` via `build-args:` or `--build-arg` leaks the
credential into image build history and layers:

```yaml
# .github/workflows/ci.yml
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: docker/build-push-action@v6
        with:
          build-args: |
            SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }}
      - run: docker buildx build --build-arg SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }} .
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/docker-build-secrets.md).
