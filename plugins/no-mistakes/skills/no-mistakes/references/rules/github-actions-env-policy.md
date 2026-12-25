# `github-actions-env-policy`

## Why and when

`env:` at workflow, job or step scope changes how every shell and tool in its
reach starts. `BASH_ENV` makes each non-interactive `bash` step source a file.
`NODE_OPTIONS` injects options into every Node process. Use this rule when a
repository wants specific values pinned, or specific names kept out entirely.
The checker hardcodes no names. A repository opts in by listing them.

## What it requires

`required` maps an env name to the only value it may have wherever it is set.
`forbidden` lists names that must not appear. Names are case-sensitive. Absence
of a required name is not reported: the rule judges values that are written, so
a step that never sets `BASH_ENV` stays silent.

The policy applies to `env:` at workflow scope, job scope, step scope, and in
steps under `runs.steps` of a composite action. A required value written as `${{ }}`
cannot be judged statically, so it is never a required-value mismatch. The rule
reports it as unanalyzable instead (see below). A forbidden name is still a
finding when its value is an expression, because the name alone is the violation.
Numbers and booleans compare as their string forms. A mapping
or list value is a mismatch. Names that appear only inside a `run:` string, and
names that are not configured, are never reported.

Set `unused` to opt in to unused-env analysis. The check reads `${{ env.NAME }}`
expressions, `if:` conditions with or without `${{ }}`, shell and PowerShell
variables in `run:` blocks, `with:` input values, and tracked scripts and
local actions invoked in the variable's scope, including the `runs.pre` and
`runs.post` entry points of local JavaScript actions. The repository files that
`node`, `tsx` and `ts-node` preload (`--import ./x.mjs`) are read too.
JavaScript, Python, and
shell files are parsed for environment reads. `shell` and `working-directory`
resolve from step to job to workflow defaults; when no shell is configured,
the default is chosen from `runs-on` — bash on Linux and macOS, PowerShell on
Windows — and an unknown runner falls back to whatever parses. A name is
reported only when every command in scope is visible and none reads it.

A name is called unused only when all three hold: no reader is found, nothing
in scope is opaque, and the name appears nowhere else in the text of its scope.
That text is every YAML key and value in scope except the `env` entry itself,
every `run:` script, and every tracked file the check reads. A name matches as a
whole word, ignoring case, where letters, digits, `_` and `-` are word
characters. A name that appears without a recognized reader is unanalyzable,
and the message names the place. The check does not try to recognize every way
a shell or runtime can read a value.

An inner `env` entry overrides an outer one (step, then job, then workflow), so
an outer variable is judged only where it is still inherited.

A command is visible when it is a shell builtin or keyword, a function defined
in the script, a basic text or file tool that takes no settings from the
environment (`echo`, `printf`, `cd`, `mkdir`, `cp`, `mv`, `rm`, `cat` and the
like), or a script the check already reads. Wrappers such as `env`, `sudo`,
`time`, `xargs`, `command` and `exec` are looked through to the program they
start. A `-c` script in `"…"` whose every expansion sits between escaped
quotes, as in `sh -c "echo \"$X\""`, is read like any literal one. With an expansion outside those quotes as well,
the script stays an unseen reader and what it visibly reads still counts. Any other command — `gh`, `npm`, `cargo`, `aws` and any other program
that may read environment variables itself — is an unseen reader, exactly like
a remote action: the variable is not called unused, and the unanalyzable
policy records why, naming the command. Remote actions, reusable workflows
without analyzable tracked code, dynamic commands, unsupported languages,
missing or untracked files, a script that pnpm, npm or npx runs in workspace
packages (its folder is not known), unparsable files, and dynamic whole-environment
access are opaque the same way. So is a PowerShell read of the whole
environment or of a computed name (`Env:` alone or with a wildcard,
`GetEnvironmentVariables()`, or `GetEnvironmentVariable` without a literal
name), and a PowerShell command given as a path, which is an external program.
So is a command that prints the whole
environment — `env` with no program, `set` with no arguments, or `export`,
`declare` or `typeset` with `-p` or no operands. Variables a shell reads
itself (`BASH_ENV`, `ENV`, `PATH`, `IFS`, `HOME`, `PS4`, `SHELLOPTS` and the
like) are never called unused. `unused.allow` names tools known to read a variable outside
visible code; a variable that any step reads is already counted, so it never
needs an `unused.allow` entry.

A JavaScript or TypeScript file is visible only when every module it imports
(`import`, `export ... from`, `require`, dynamic `import()`) is a Node.js
built-in. Any other import — a package, or a local file, which this check does
not follow — is an unseen reader named by the module. Type-only imports are
erased at runtime and stay visible. A Python file follows the same rule
against the standard library: `import boto3` or a relative import of a local
module is an unseen reader named by the module. A script that starts or loads
code — `child_process`, `worker_threads` or `cluster` in JavaScript,
`subprocess`, `multiprocessing`, `os.system`, `os.exec*`, `os.spawn*`,
`os.popen`, `runpy`, `importlib` or `ctypes` in Python — passes its
environment on and is an unseen reader. So are `asyncio.create_subprocess_exec`,
`asyncio.create_subprocess_shell` and `pty.spawn`, however they are imported. Variables the runtime or basic tools
read themselves are never called unused either: names starting with `NODE_`
or `PYTHON`, plus `TZ` (which `date` and `ls` read), `TMPDIR` and `LANGUAGE`.
`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY`, `SSL_CERT_FILE` and
`SSL_CERT_DIR`, in upper or lower case, are never called unused either:
`urllib` and common tools read proxy and certificate settings themselves.

## Valid example

```yaml
env:
  BASH_ENV: /dev/null
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - name: mentions names only in a script
        run: echo "NODE_OPTIONS=--inspect"
      - name: name outside the policy
        env:
          OTHER_OPTIONS: --inspect
        run: echo ok
```

With `unused` enabled in its own configuration, a workflow whose variables are
all read in visible code stays clean:

```yaml
# .no-mistakes.yml
rules:
  - rule: github-actions-env-policy
    scope: repository
    options:
      unused: true

# .github/workflows/ci.yml
on: push
jobs:
  build:
    env:
      DEPLOY_ENV: production
    steps:
      - run: echo "$DEPLOY_ENV"
```

## Counterexample

With `required: { BASH_ENV: /dev/null }` and `forbidden: [NODE_OPTIONS]`:

```yaml
env:
  BASH_ENV: ./setup.sh
jobs:
  build:
    runs-on: ubuntu-latest
    env:
      NODE_OPTIONS: --max-old-space-size=4096
    steps:
      - run: echo hello
```

With `unused` enabled, a variable no visible reader uses is reported:

```yaml
# .no-mistakes.yml
rules:
  - rule: github-actions-env-policy
    scope: repository
    options:
      unused: true

# .github/workflows/ci.yml
on: push
jobs:
  build:
    env:
      STALE_TOKEN: value
    steps:
      - run: echo hello
```

A step that starts `gh`, `npm`, `cargo` or any other program is opaque instead:
the variable is not reported, and the unanalyzable policy records the command.

## Fix

Set the required value and delete forbidden names.

```yaml
env:
  BASH_ENV: /dev/null
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: echo hello
```

## Suppression

Use a YAML comment on the env line to keep. `no-mistakes-disable-line
github-actions-env-policy` applies to the same line,
`no-mistakes-disable-next-line github-actions-env-policy` to the next line, and
`no-mistakes-disable-file github-actions-env-policy` skips the file.

```yaml
steps:
  - run: ./build.sh
    env:
      BASH_ENV: ./setup.sh # no-mistakes-disable-line github-actions-env-policy
```

## Options and defaults

Each `include` entry must be a valid glob. Variable names in `required` and
`forbidden` must be non-blank.

`required` defaults to `{}` and maps a name to a string, number, boolean,
or YAML null. Null is normalized to the empty string. `forbidden` defaults to `[]`. A name cannot be both required and forbidden;
that is a configuration error, as is a non-scalar required value. With both
empty and `unused` unset the rule reports nothing, so it is opt-in.

To fix a name reported as appearing somewhere without a recognized reader,
remove the variable if that text does not read it, or add it to
`unused.allow` if it does.

`unused` defaults to off. `unused: true` enables unused-env analysis with no
allow list. A mapping enables the same analysis and accepts `allow`, a list of
nonblank names read by tools outside visible code. `unused: false` is the same
as omitting it. When enabled, readers include `${{ env.NAME }}` expressions,
shell and PowerShell variables in reachable `run:` scripts, `with:` input
values, and tracked JavaScript, Python and shell files invoked in scope,
including tracked local actions. A command counts as visible only when it is a
shell builtin or keyword, a function defined in the script, a basic text or
file tool (`echo`, `printf`, `cd`, `mkdir`, `cp`, `mv`, `rm`, `cat` and the
like), or a script the check already reads; wrappers (`env`, `sudo`, `time`,
`xargs`, `command`, `exec`) are looked through to the program they start. Any
other command is an unseen reader, and remote actions, reusable workflows
without analyzable tracked code, dynamic commands, unsupported or unparsable
files, missing or untracked files, and dynamic whole-environment access are
opaque the same way: they prevent an unused verdict and follow the
unanalyzable policy, naming the command. Variables a shell reads itself are
never reported.

`unanalyzable` inherits the repository setting when present and otherwise
defaults to `advise`.

`include` defaults to `.github/workflows/**/*.yml`,
`.github/workflows/**/*.yaml`, `.github/actions/**/action.yml`, and
`.github/actions/**/action.yaml`. A nonempty list replaces those globs.
An empty list uses the defaults.

```yaml
rules:
  - rule: github-actions-env-policy
    scope: repository
    options:
      required:
        BASH_ENV: /dev/null
      forbidden:
        - NODE_OPTIONS
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

An unreadable file yields an unanalyzable diagnostic at line 1. Invalid YAML
yields one at the parser's reported line, or at line 1 when the parser has no
location. Set `rule.message` on the application to replace the diagnostic text.
The checker does not evaluate `${{ }}` expressions: a required name whose
value contains `${{` abstains from the mismatch check and records a diagnostic
(for example `env: { BASH_ENV: ${{ vars.SHELL_INIT }} }` or
`${{ matrix.init }}`). A non-mapping, non-null `env:` value at workflow, job, or
step scope (such as `env: ${{ fromJSON(vars.EXTRA_ENV) }}`), non-mapping
workflow documents, `jobs`, job entries, step entries, or composite `runs`,
non-sequence `steps:` values, non-string `jobs` keys, and YAML merge keys
(`<<:`) are also reported as unanalyzable so dynamic or opaque shapes cannot
bypass `forbidden` or `required` rules silently. `options.unanalyzable`
controls these diagnostics (`advise | report |
ignore`, default `advise`): `advise` records a non-failing advisory, `report`
makes it a failing finding, and `ignore` drops it. Write literal mappings,
step sequences, and literal required values to have them verified, or suppress
the line when the expression is safe.

A ` #` inside a quoted key or value is not treated as a comment when locating
finding lines.

## Related rules

[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
applies the same require-or-ban policy to `with:` inputs.

## Invalid UTF-8

Invalid UTF-8 is decoded lossily and scanned, so a violation next to a stray
byte is still reported.
