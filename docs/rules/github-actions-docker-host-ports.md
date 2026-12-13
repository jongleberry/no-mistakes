<!-- cspell:ignore nerdctl podman setsid tlsverify -->

# `github-actions-docker-host-ports`

## Why and when

Use this rule when a workflow or composite action starts a container with
`docker run` on a hosted or shared runner. A publish mapping that names a
literal host port (`5432:5432`, `127.0.0.1:5432:5432`) binds that port on the
runner. The next job that asks for the same port fails. Docker can allocate
the host port instead.

The rule is opt-in. Listing it is what turns it on. It is off by default and
is not part of a recommended or strict preset. It reports only a mapping it
can judge. A dynamic publish word stays silent. These forms are not judged:
an `ssh` remote command, an unknown flag before `-p` or `--publish`, and a
YAML merge key (`<<`), which is not applied. Engine-specific global flags
before `run` (`podman --remote`, `nerdctl --namespace`) are not judged. A
literal command inside `bash -c`, `sh -c`, `zsh -c`, or `eval` is judged,
including when `sudo` precedes that shell.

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
`--`, `--user`, `--preserve-env`, and boolean flags such as `-i`), `env`
(including a path, `-C`, and `-S`), `timeout` (including `-s` and `-k`),
`xargs`, an assignment, or a shell prefix (`if`, `time`, `exec`, `setsid`,
`(`, and the same family) does not hide the command. `bash`, `sh`, and `zsh`
with `-c`, `-lc`, or `-O`, and `eval`, are read again as a script when the
operand is a literal word. Client globals
before the subcommand (`--context`, `-c`, `--tls`, `--tlsverify`, `--host`,
`-H`, `--config`, `--log-level`, `-l`, and the `--tls*` file flags) are
skipped. Flags before the image are parsed when this rule knows them. An
unknown `--name=value` flag is skipped. Any other unknown flag stops the
scan, and publish flags already seen stay findings. A command
substitution or backtick is judged when the publish word itself is literal;
a substitution used as the publish value is not a finding. A heredoc body is
not scanned, including when a space precedes the delimiter. A `docker run`
after the terminator, or on the operator line after `|` or `&&`, is judged.
A `run` value that
is not a string is not a finding. A `-p` after the image is the container
command, not a publish mapping. Flow-style
steps that the line scan cannot place are reported on line 1.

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

## Invalid UTF-8

Invalid UTF-8 is decoded lossily and scanned, so a violation next to a stray
byte is still reported. Other read failures in selected files follow the
[unanalyzable policy](#unanalyzable-inputs).
