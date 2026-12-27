<!-- cspell:ignore nerdctl nohup podman setsid tlsverify -->

# `github-actions-docker-host-ports`

For `${{ matrix.command }}`, the rule checks each literal command from
`strategy.matrix`, including `include` rows and omitting excluded combinations.
A finding names the failing value, such as `docker run -p 8080:80 nginx`.
A separate literal command in the step is reported once without a matrix label.
A host port written as an expression, such as `-p ${{ matrix.port }}:5432`,
stays allowed even when the matrix lists literal ports. When a shell runs a matrix
expression as its script, such as `bash -c '${{ matrix.command }}'`, the rule
cannot verify the published ports and applies the unanalyzable policy. With
`requireWorkspaceUser` enabled, the workspace diagnostic covers the same
script once. A direct unresolved command still triggers a diagnostic only
with that option enabled. Findings from multiline matrix expressions point
to the opening `${{` so line suppressions apply there. A separate command
after `}};` belongs to the closing line.

In a shell script or an `eval` operand, any part of a command name can
come from the matrix. The rule recognizes dot and bracket access, including
`eval ${{ matrix['command'] }}`, and combined names such as
`bash -c 'cd app && ${{ matrix.tool }}/bin/start'`. In
`sh -c 'echo ${{ matrix.command }}'`, the command is `echo`, so the
matrix argument alone triggers no Docker diagnostic.

## Why and when

Use this rule when a workflow or composite action starts a container with
`docker run` on a hosted or shared runner. A publish mapping that names a
literal host port (`5432:5432`, `127.0.0.1:5432:5432`) binds that port on the
runner. The next job that asks for the same port fails. Docker can allocate
the host port instead.

## What it catches

The rule reads workflow files directly under `.github/workflows/*.{yml,yaml}`
and composite `action.yml` / `action.yaml` files under `.github/actions/`. A
file in a subdirectory of `.github/workflows/` is not a workflow GitHub runs,
so it is ignored. Inside those files it reads `run:` strings on workflow job
`steps` and on composite `runs.steps`. Other action kinds are skipped, because
GitHub does not execute `runs.steps` unless `using` is `composite`.

It flags `-p` and `--publish` when the host port is a literal number or a
literal range (`5432`, `8000-8002`), including an IP prefix
(`127.0.0.1:5432:5432`, `[::1]:5432:5432`) and a `/tcp` or `/udp` suffix. These forms are allowed:

- Docker-allocated ports: `127.0.0.1::5432`, `::5432`, `[::1]::5432`,
  `0:5432`, `127.0.0.1:0:5432`, and a container port alone (`5432`).
- Variable host ports: `$PORT:5432`, `${PORT}:5432`, and `${{ ... }}:5432`.

The command word is `docker`, `podman`, or `nerdctl` (a path whose last
segment is one of those counts) followed by `run` or `create`, including
`container run` and `container create`. A leading `sudo` (including
`--`, `--user`, `--prompt`/`-p`, `--preserve-env`, and boolean flags such as `-i`), `env`
(including a path, `-a`/`--argv0`, `-C`, and `-S` option/assignment payloads), `timeout` (including `-s` and `-k`),
`xargs`, an assignment, or a shell prefix (`if`, `time`, `exec`, `nohup`, `setsid`,
`(`, and the same family) does not hide the command. An unread wrapper option
or `env -S` command payload that may hide a container command follows
`options.unanalyzable`. `bash`, `sh`, and `zsh`
with `-c`, `-lc`, or `-O`, and `eval`, are read again as a script when the
operand is a literal word. Client globals
before the subcommand (`--context`, `-c`, `--tls`, `--tlsverify`, `--host`,
`-H`, `--config`, `--log-level`, `-l`, and the `--tls*` file flags) are
skipped. Flags before the image are parsed when this rule knows them;
value-taking `--volume-driver` and `--detach-keys` are known, so a publish
flag after either is still judged. An unknown `--name=value` flag is
skipped. Any other unknown flag stops the scan, and publish flags
already seen stay findings. A command
substitution or backtick is judged when the publish word itself is literal;
a substitution used as the publish value is not a finding. A heredoc body is
not scanned, including when a space precedes the delimiter. A `docker run`
after the terminator, or on the operator line after `|` or `&&`, is judged.
A redirect (`2>&1`, `> file`, `&>file`, `<<< text`) and its target are not
arguments, so a publish flag written after one is judged. With
`requireWorkspaceUser`, so is a `-v`, `--mount` or `--user` written after one.
A `run` value that
is not a string is not a finding. A `-p` after the image is the container
command, not a publish mapping. Flow-style
steps that the line scan cannot place are reported on line 1.

Set `requireWorkspaceUser: true` to also report `run` or `create` commands
that bind-mount the workspace without a literal non-root `--user` or `-u`.
Workspace sources include `$PWD`, `$(pwd)`, `${{ github.workspace }}`,
`$GITHUB_WORKSPACE`, and relative paths, in both `-v` and `--mount type=bind`
forms. Read-only mounts, named volumes, and mounts with a literal non-root
user stay quiet. Absolute or otherwise uncertain sources, including a
current-directory mount after the working directory is customized or changed,
follow the unanalyzable policy; so do dynamic sources, users, commands, and
Docker subcommands.

## Valid example

Let Docker choose the host port.

```yaml
jobs:
  db:
    runs-on: ubuntu-latest
    steps:
      - run: docker run -p 127.0.0.1::5432 postgres
      - run: docker run -p 0:5432 postgres
```

A container port alone also asks Docker to allocate the host port:

```yaml
      - run: docker run --publish 5432 postgres
```

## Counterexample

This mapping pins host port 5432 on the runner:

```yaml
jobs:
  db:
    runs-on: ubuntu-latest
    steps:
      - run: docker run -p 5432:5432 postgres
```

## Related rules

[`github-actions-script-expressions`](github-actions-script-expressions.md)
rejects untrusted expressions inside `run` scripts.
[`github-actions-checkout-credentials`](github-actions-checkout-credentials.md)
flags a checkout that persists a write token. This rule judges literal host
ports on `docker`, `podman`, and `nerdctl` `run` and `create` publish
mappings, and on job `services:` and `container:` `ports:`.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-docker-host-ports.md)
