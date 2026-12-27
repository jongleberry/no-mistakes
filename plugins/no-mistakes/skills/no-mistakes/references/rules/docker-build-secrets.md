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

A value can also reach a build argument through a variable:
`--build-arg TOKEN=$NAME`, `${NAME}`, or `${{ env.NAME }}` (the last one in
`build-args:` too). `NAME` holds a secret when the step, job, or workflow
`env:` (in that order of precedence) binds it to a secret expression, or when
it is listed in `secretNames` and no `env:` binds it to a literal. In the same
script, an assignment from a secret carries it to the new name, and a literal
assignment on the way to the command clears it. `'$NAME'`, `\$NAME`,
`${#NAME}`, `${NAME:+word}`, and the output of `$(...)` pass no value of
`NAME`. What a `(...)`, a `$(...)`, a pipeline segment or a background job
assigns or exports stays in it. Writes to `$GITHUB_ENV` in other steps are not
followed, so bind the value in `env:` for the rule to see it under an unlisted
name.

A secret that only decides the result of an expression is not in the value of
the variable: it is compared or negated, on the left of `&&`, or an argument of
`contains`, `startsWith`, or `endsWith`, as in
`HAS_KEY: ${{ secrets.KEY && 'yes' || 'no' }}`. A secret that can be the result
(`A && secrets.KEY`, `secrets.KEY || 'x'`, `format()`, `toJSON()`) still counts.
A `secretNames` variable is cleared only when the whole value is such a test.
This applies to a variable, not to a `${{ secrets.* }}` expression written in
the argument itself, which is always reported. `--build-arg NAME` without `=` takes the value from the
environment of the command: it is reported when a prefix assignment
(`NAME=$KEY docker build`), a wrapper assignment (`env TOKEN=$NPM_TOKEN docker build --build-arg TOKEN .`,
`sudo TOKEN=$NPM_TOKEN docker build --build-arg TOKEN .`), `env:`, or an
`export` in the same script puts a secret there, and cleared when `env -u NAME`,
`env -i`, `env -`, or `exec -c` removes it before `docker` runs. Wrapper options
on `env` (including `-a` / `--argv0`), `sudo` (including `--prompt` / `-p`),
`nohup`, `exec`, `time`, `command`, `builtin`, and `noglob` are skipped by the
shared wrapper reader; unread wrapper options and `env -S` command payloads
follow `options.unanalyzable`.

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
follows `unanalyzable`, and a script path that names it is not followed.

A script whose path is known, such as `source "$here/lib.sh"`, is followed even
after a `cd` that cannot be read. Relative paths inside it then follow
`unanalyzable`. A script that calls itself through such a path is read at most
twice in one chain of calls.

Bash arithmetic can specify a base before a parameter expansion. For example,
`(( 10#$1 > 10#$2 ))` compares decimal values even with leading zeros.
The check continues scanning Docker commands in the script.

A quoted test such as `[ "$1" = apple ]` in a continued `RUN` is shell code.
It leaves later `ARG` and `ENV` declarations visible to the rule.

Secrets written to temporary files and copied via `COPY` are outside this
check's scope.

## Options and defaults

The rule is off unless enabled. With empty `secretNames` and
`reportSecretExpressions: false`, it reports nothing; when `secretNames` is
empty and `reportSecretExpressions: true`, Dockerfile `ARG`/`ENV` checks are
skipped while `${{ secrets.* }}` build args in workflows and scripts are still
checked.

- `options.secretNames` (default: `[]`): list of variable names (`[A-Za-z_][A-Za-z0-9_]*`) considered build-time secrets across Dockerfiles (`ARG`/`ENV`), `build-args:`, and `--build-arg`.
- `options.reportSecretExpressions` (default: `true`): report any `${{ secrets.* }}` expression in `build-args:` or `--build-arg`, even if the target build-arg name is not listed in `secretNames`.
- `options.buildPushActions` (default: `["docker/build-push-action"]`): action repository names (`owner/repo`, without `@ref`) whose `with.build-args` input is inspected.
- `options.dockerfileGlobs` (default: `["**/Dockerfile", "**/Dockerfile.*"]`): repository globs selecting Dockerfiles to inspect for configured `secretNames`.
- `options.excludePaths` (default: `[]`): repository globs excluded from scanning.

```yaml
rules:
  - rule: docker-build-secrets
    scope: repository
    options:
      secretNames:
        - SENTRY_AUTH_TOKEN
```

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

## Fix

Replace leaked build arguments with BuildKit secret mounts:

- In CLI commands, bind `NAME: ${{ secrets.NAME }}` in the step's `env:` and
  replace `--build-arg NAME=...` with `--secret id=NAME,env=NAME`. `env=` reads
  only the environment, so `export` a variable that only the shell sets.
- On `docker/build-push-action`, move the entry from `with.build-args` to
  `with.secrets` (and bind `env:` too when the step itself needs the secret).
- In Dockerfiles, remove `ARG NAME` / `ENV NAME` and read `/run/secrets/NAME`
  inside `RUN --mount=type=secret,id=NAME`.

## Analysis and uncertainty

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

Direct workflow and shell script inspection covers POSIX shells only (non-POSIX
shells such as `pwsh` are skipped). Dockerfiles report only configured
`options.secretNames`. A CLI argument is reported for such a name, for a
`${{ secrets.* }}` expression, or for a variable that holds one as described
above.
Malformed YAML, syntax errors in shell scripts or Dockerfiles, unsupported
Dockerfile `escape` directives, unreadable workflow/script/Dockerfile files, and
unclosed `${{` expressions follow the shared `options.unanalyzable` policy
(`report` by default, or `advise` / `ignore`).

## Suppression

Use `no-mistakes-disable-file docker-build-secrets` at the top of a workflow,
composite action, shell script, or Dockerfile, or `no-mistakes-disable-line` /
`no-mistakes-disable-next-line` above the offending entry:

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: |
          # no-mistakes-disable-next-line docker-build-secrets
          docker build --build-arg SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }} .
```

## Related rules

- [`container-image-policy`](container-image-policy.md) enforces allowed
  container registries and digest pinning across Dockerfiles and workflows.
- `github-actions-env-policy` governs
  `env:` variables declared inside GitHub Actions workflows.
- `github-actions-docker-host-ports`
  flags `docker run` commands in steps that pin literal host ports.
