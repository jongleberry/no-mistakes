<!-- cspell:ignore ccore nohup pwsh XGET -->

# `github-actions-run-command-policy`

For `${{ matrix.command }}`, the rule checks each literal command from
`strategy.matrix`, including `include` rows and omitting excluded combinations.
A finding names the failing value, such as `gh api -f key=value repos/a/b`.
A separate literal command in the step is reported once without a matrix label.
Matrix expressions in arguments keep their original expression text.
Computed commands and `fromJSON` matrices follow the rule’s `unanalyzable` policy
when the command cannot be determined.

## Why and when

Workflow and composite-action `run` scripts invoke CLIs whose safe use depends
on specific flags or argument shapes:

- `gh api` with `-f` or `-F` silently switches to `POST` unless `--method` (or
  `-X`) is passed.
- A hand-built `?key=value` query string inside a `gh api` endpoint mixes
  untrusted or interpolated data with query syntax instead of using structured
  `-f` / `-F` fields and `--method GET`.
- A CI `git commit` should pass `-c core.hooksPath=/dev/null` so checked-out
  repository hooks cannot execute.

This rule is opt-in and has no hardcoded commands. A repository declares the
exact commands, required arguments or argument pairs, forbidden argument
patterns, and messages it wants to enforce, or one wrapper that every command
must run under.

## What it catches

The rule parses `run` scripts in workflow files directly under
`.github/workflows/*.{yml,yaml}` and composite actions under
`.github/actions/**/action.{yml,yaml}` using the shared shell script parser.
When `options.shellFiles` is configured, it also scans matching standalone shell
scripts with the same parser, policy evaluation, abstentions, and suppressions.

For each configured entry in `options.commands`:

- `command` matches the executable basename (for example `gh` or `/usr/bin/gh`)
  followed by any configured subcommand tokens (for example `api` or `commit`).
  Global flags before a subcommand (such as `git -C packages/app commit` or
  `git -c core.hooksPath=/dev/null commit`) are skipped using `valueFlags` and
  any flag inferred from a two-token argument pair.
- Leading shell wrappers (`if`, `then`, `do`, `env`, `sudo`, `command`, `exec`,
  `nohup`, `time`, `xargs`, and leading `KEY=VALUE` assignments), nested
  `bash -c` / `sh -c` / `zsh -c` literal scripts, and `$(...)` / backtick
  command substitutions are inspected. Single-quoted strings and `$(( ... ))`
  arithmetic expansions are not executed as commands.
- If `whenAnyArgs` is non-empty, the policy applies only when at least one
  listed argument or argument pair is present on the invocation. A dynamic
  word is uncertain when it could expand to a listed flag, including an
  option-shaped word (`tool run "$MODE"` or `tool run "--${MODE}"` with
  `whenAnyArgs: [--write]`). The policy abstains only when that uncertainty
  could still hide a missing requirement or exemption. A requirement that is
  already present stays quiet (`tool run --strict "--${MODE}"` with
  `requireArgs: [--strict]`).
- If `unlessAnyArgs` is non-empty, the policy is skipped when any listed
  argument or argument pair is present (for example `unlessAnyArgs: [graphql]`
  so `gh api graphql -f query=...` stays exempt from requiring `--method`).
  Non-flag single-token matchers match positional arguments only, so values
  consumed by `valueFlags` (such as `-q graphql`) never exempt a command. A
  dynamic word that could expand to a `valueFlags` entry makes a following
  positional exemption uncertain: `tool emit "$OPT" exempt` with
  `valueFlags: [--label]` and `unlessAnyArgs: [exempt]` does not skip the
  policy. An option-shaped dynamic word is treated the same way
  (`gh api "--${FLAG}" graphql` with `valueFlags: [--jq]` and
  `unlessAnyArgs: [graphql]`). Literal `--label exempt` and literal
  `--jq graphql` still consume the following word.
- Every entry in `requireArgs` must be present. If `requireAnyArgs` is
  non-empty, at least one listed alternative must be present. Flag matchers
  skip values consumed by `valueFlags`, accept separate (`--method GET`,
  `-c core.hooksPath=/dev/null`), inline (`--method=GET`,
  `-c=core.hooksPath=/dev/null`), and attached short value flag (`-XGET`,
  `-ccore.hooksPath=/dev/null`) forms, and stop at `--`. Required flags listed
  in `valueFlags` must also have a non-empty value (`--method=`, `-X ""`, and a
  dangling `-X` do not satisfy the requirement). A splitting expansion after
  that `--` cannot supply a flag: `gh api -f x=1 -- $ENDPOINT` still misses
  `--method` or `-X`. A `--` consumed as a `valueFlags` value does not end
  option parsing, so a splitting word after it can still hide a missing flag.
- Every entry in `forbidArgPatterns` tests either all arguments (`scope: any`,
  the default) or positional arguments after the subcommand (`scope:
  positional`, skipping options and values consumed by `valueFlags`). When an
  expanded option may consume a value, the check follows both argument paths
  and still reports a forbidden match on a word that stays positional in both.
- Commands that are not configured stay silent.

When the parser encounters a command it cannot statically analyze—such as a
dynamic command name (`$CMD ...` or `$DIR/$TOOL ...`), `eval`, a dynamic
`bash -c "$SCRIPT"`, a dynamic subcommand on a configured base command, an
unquoted word-splitting expansion before `--` that could supply a required
argument, a dynamic value for a required flag (`--method "$METHOD"`), a dynamic positional
that could match an `unlessAnyArgs` exemption when a requirement would
otherwise fail (`gh api -f x=1 "$ENDPOINT"` with `unlessAnyArgs: [graphql]`),
a dynamic word that could expand to a configured flag (`tool run "$MODE"`
or `tool run "--${MODE}"` with `whenAnyArgs: [--write]`; a requirement that
is already present does not abstain), to an inline `flag=value` on a single
flag gate (`tool run "${FLAG}=true"`), to an inline `flag=value` or attached
short form on a gate or requirement (`tool run "${FLAG}GET"` with
`valueFlags: [-X]` and `requireArgs: [-X]`), or to a `valueFlags` entry that would
consume the next word (`tool emit "$OPT" exempt` with `valueFlags: [--label]`,
or `tool run "--label${TAIL}" --skip` with `unlessAnyArgs: [--skip]`),
a dynamic word that could expand to `--` before a later required flag
(`tool run "$STOP" --strict`, including when another flag sits between them),
a configured token whose text equals an expansion's source (`tool run "$REMOTE"`
with `unlessAnyArgs: ["$REMOTE"]`), a command substitution whose `)` sits inside
quotes (`--method="$( : ')' )"`), an escaped closing `)` (`--method="$( : \) )"`),
quotes inside a nested `$(...)`, or an unterminated quote, expansion, or
here-document—it abstains from
reporting a policy violation and records a diagnostic under the configured
uncertainty policy. A variable-prefixed
path whose final path segment is a literal matching no configured policy
`command[0]` and not a known shell (`sh`, `bash`, `zsh`, `dash`, `ksh`, `fish`,
`pwsh`) or wrapper command (`env`, `sudo`, `xargs`, `nohup`, `time`, `exec`,
`command`), such as `$GITHUB_ACTION_PATH/build-images.sh --tag "$TAG"`, abstains
silently without emitting an advisory; any command substitutions inside its
arguments are still inspected.

Commands are found where the shell runs them:

- An escaped quote is a literal character. In `echo it\'s done` no quote opens,
  and `\"` does not close a `"…"` string. Inside `'…'` a backslash is literal,
  and `\\` escapes only the backslash, so the quote after it counts. A step for
  PowerShell, `cmd` or a runner that may be Windows (with no `shell`, a
  `runs-on` that names Windows or is an expression) is the exception: there `\"`
  is a backslash and a quote, as in `"C:\tools\"`. A shell started through
  `env`, as in `shell: /usr/bin/env bash {0}`, is read as the shell it starts.
- An escaped `;` ends the arguments of `find -exec`, with or without a space
  before the next operator: `find . -exec x {} \;&& y` runs `y`.
- A `-c` script in `"…"` whose every expansion sits between escaped quotes, as
  in `sh -c "echo \"a $X\" && ls"`, is read: its commands are written out. An
  expansion anywhere else in it, as in `sh -c "echo $X"`, leaves the script
  dynamic. With both, as in `sh -c "cd \"$DIR\" && npm publish --tag $TAG"`, the
  script is reported as dynamic and its written commands are checked as well.
  Under `requireWrapper` such a shell is still one that cannot be read.
- The first command of a function body written on the definition's line
  (`name() { x; }`, `name () (x)`, `function name { x; }`) is checked like a
  body on its own lines, whether or not the function is called. The header runs
  nothing, so `tar() { :; }` is not a `tar` command.
- A command on the line of its `case` pattern (`a) x ;;`) is checked like one on
  its own line. The pattern runs nothing, so `tar) …`, `x|tar) …` and
  `"$WANTED") …` are not commands; `$(…)` in a pattern runs and is checked.
- `$(…)` and backticks in an unquoted here-document are checked. A quoted
  delimiter (`<<'EOF'`, `<<\EOF`) and `\$(` are literal. A substitution there
  that never closes is recorded as a diagnostic.
- The script of `bash -c`, `sh -c` or `zsh -c` is the first word after the
  shell's options, as in `bash -c -e '…'`, `bash -c -- '…'` and
  `bash -euo pipefail -c '…'`. Bash's long options count with one dash too, as
  in `bash -login -c '…'`, and after `--version`, `--help` or a usage error
  nothing runs. A `[bash]` entry reads the shell's options only when one begins
  with `+`, is `--init-file`, or is a cluster such as `-euo pipefail` that takes
  a value in a later word. A lone `-o`, `-O` or `--rcfile` with its value does
  not count.

## Options and defaults

`options.commands` defaults to `[]` and `options.requireWrapper` is unset, so
the rule reports nothing until one of them is configured.
`options.include` defaults to `[]`, which selects `.github/workflows/*.{yml,yaml}`
and `.github/actions/**/action.{yml,yaml}`; an explicit glob list narrows the
matched files within those workflow and composite-action paths.
`options.shellFiles` defaults to `[]`, which selects no standalone shell scripts;
an explicit repo-relative glob list (for example `["scripts/**/*.sh"]`) adds
matching standalone shell scripts within the rule's scope (workflow and
composite-action YAML files keep their YAML handling and are not scanned twice).
`options.unanalyzable` accepts `advise`, `report`, or `ignore`. It inherits
the repository-level `unanalyzable` setting when omitted. With neither
setting, the rule uses `advise`. Definite command-policy violations remain
findings in all three modes. Invalid option values—including invalid globs in `include` or `shellFiles`,
malformed regexes, or empty command entries—fail early at config load with exit
code 2.

| Option | Default | Behavior |
| --- | --- | --- |
| `commands` | `[]` | List of command policy entries. Each entry requires a non-empty `command` token array and at least one of `requireArgs`, `requireAnyArgs`, `forbidArgPatterns`, or `requireEnv`. |
| `commands[].command` | Required | Exact command tokens to match, such as `[gh, api]` or `[git, commit]`. |
| `commands[].valueFlags` | `[]` | Flags known to consume the following token when written without `=`. Used to separate flag values from subcommands and positional arguments, and to require non-empty values when a flag is required. Two-token flag pairs in `whenAnyArgs`, `unlessAnyArgs`, `requireArgs`, and `requireAnyArgs` are added automatically. |
| `commands[].whenAnyArgs` | `[]` | Optional guard list of arguments or adjacent token pairs; when non-empty, the policy applies only if at least one matches. |
| `commands[].unlessAnyArgs` | `[]` | Optional exemption list of arguments or adjacent token pairs; when any matches, the policy is skipped. Non-flag entries match positional arguments. |
| `commands[].requireArgs` | `[]` | Arguments or adjacent token pairs that must all be present on every matching command. |
| `commands[].requireAnyArgs` | `[]` | Alternative arguments or adjacent token pairs; at least one must be present. |
| `commands[].forbidArgPatterns` | `[]` | Regex checks with `{ pattern, scope?, message? }`, where `scope` is `any` (default) or `positional`. |
| `commands[].requireEnv` | `[]` | Environment variable names required on every matched invocation. A literal name in step, job, or workflow `env` satisfies it, as does a leading `NAME=value` assignment on the command. Malformed or dynamic env mappings produce an uncertainty diagnostic rather than proof of absence, as does an earlier step in the job that uses an action or writes to `$GITHUB_ENV`. |
| `commands[].message` | Omitted | Optional policy explanation appended to findings from this entry. |
| `requireWrapper.command` | Unset | Command that every external command must run under, such as `timeout`. |
| `requireWrapper.except` | `[]` | Commands that may run without it, each a token list matched like `commands[].command`. Operands after the first token may hold `$GITHUB_WORKSPACE`, `${GITHUB_WORKSPACE}`, `$GITHUB_ACTION_PATH`, or `${GITHUB_ACTION_PATH}` (without `..`) for exact quoted source matching when the variable is not assigned, unset, or uncertain. |
| `requireWrapper.maxPerStep` | Unset (no limit) | Most wrapped commands one `run` step may start one after another. A whole number of at least 1; anything else is an options error. |
| `include` | `[]` | Optional repo-relative globs narrowing the checked workflow and action files. |
| `shellFiles` | `[]` | Optional repo-relative globs selecting standalone shell scripts to check with the same command policies. |
| `unanalyzable` | Repository setting, then `advise` | Controls diagnostics for inputs the rule cannot analyze (`advise`, `report`, or `ignore`). |

```yaml
rules:
  - rule: github-actions-run-command-policy
    scope: repository
    options:
      shellFiles:
        - scripts/**/*.sh
      commands:
        - command: [gh, api]
          valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
          whenAnyArgs: [-f, -F, --field, --raw-field]
          unlessAnyArgs: [graphql]
          requireAnyArgs: [--method, -X]
          message: "gh api with -f/-F defaults to POST; pass --method (or -X) explicitly."
        - command: [gh, api]
          valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
          forbidArgPatterns:
            - pattern: '\?'
              scope: positional
          message: "Pass query parameters with -f/-F and --method GET instead of a query string in the endpoint."
        - command: [git, commit]
          valueFlags: [-c, -C, --git-dir, --work-tree]
          requireArgs:
            - [-c, core.hooksPath=/dev/null]
          message: "Run CI commits with -c core.hooksPath=/dev/null so repository hooks cannot execute."
        - command: [deploy-tool]
          requireEnv: [API_TOKEN, DEPLOY_TARGET]
          message: "Deployment credentials must be explicit step, job, or workflow env."
```

Bash comparisons such as `[[ "$code" == 204 || "$code" == 404 ]]` and arithmetic
such as `(( $count > 0 ))` use values as operands. A command substitution still
runs a command, so `(( $(git push) > 0 ))` checks `git push` against the configured
policy. The same distinction applies to arithmetic loop headers.

## `requireWrapper`

```yaml
rules:
  - rule: github-actions-run-command-policy
    scope: repository
    options:
      requireWrapper:
        command: timeout
        except: [[echo], [du]]
        maxPerStep: 1 # optional
```

It works alone or beside `commands`, on the same files (`include`,
`shellFiles`). A finding names the command and the wrapper. The rule's
`message` is shown before the default advice. The advice names `except` only when an
entry can excuse the command, and gives the file name to list for a path.

The wrapper covers the one command it starts, with everything that command
runs. `timeout 5 a | b` covers `a` only. Text that the outer shell expands
first is not covered: `timeout 5 x "$(y)"` reports `y`.

| Script | Result |
| --- | --- |
| `timeout -k 5 10 x`, `timeout --signal=KILL 10 x`, `/usr/bin/timeout 10 x` | Pass |
| `timeout 5 bash -c '…'`, `timeout 5 xargs x` | Pass, whatever the script or input holds |
| `a \| b`, `a && b`, `a \|\| b`, `(a)`, `{ a; }`, `! a`, `if`/`elif`/`while`/`until`/`for`, `case` arms, function bodies | Each command is checked |
| `$(a)`, backticks, `<(a)`, substitutions in unquoted here-documents, `[[ ]]`, `(( ))` | Checked |
| Quoted here-document bodies, `case` patterns, `for` word lists | Data, not commands |
| `FOO=1 x`, `env x`, `sudo x`, `command x`, `exec x`, `nohup x`, `time x` | `x` is checked. `sudo timeout 5 x` passes |
| `env`, `sudo -v`, `nohup` with nothing to start | The launcher itself is checked |
| `xargs x` | `x` is reported. `xargs timeout 5 x` reports `xargs`, which the wrapper does not bound |
| A launcher option the rule does not know | Reported |
| `bash -c '…'`, also `sh`, `zsh`, `dash`, `ksh`, after any options (`-euo pipefail`, `--noprofile --norc`) | Commands in a literal script are checked. If none is reported, the shell is |
| `bash script.sh`, `./script.sh` | Reported. The file is not read, so `except: [[bash]]` passes `bash script.sh` |
| `bash -c "$SCRIPT"`, `bash -s`, `bash <<'EOF'`, `curl … \| bash`, a shell option the rule does not know | Reported, even with `except: [[bash]]`: the commands are not read |
| Builtins: `cd`, `export`, `set`, `test`, `[`, `echo`, `printf`, `read`, `exit`, `kill`, `command -v`, `exec >log` and the rest of Bash's list | Pass without an `except` entry |
| A builtin's external form: `/bin/echo`, `env test`, `sudo kill`, `exec printf`, `xargs echo` | Checked like any command |
| `eval`, `source`, `.`, `mapfile -C`, `compgen -C` | Reported: they run text the rule does not read |
| `trap 'a' EXIT` | Commands in a literal action are checked. A double-quoted action with a variable is reported |
| A function call, defined at top level before the call (or, inside a function, before the script's first function call) | Pass. The body is checked |
| A call before the definition, or of a function defined in a branch, subshell or background job, or removed by `unset` | Reported |
| `$TOOL x`, `"$@"`, `${{ inputs.cmd }}`, `"$DIR/$SCRIPT"`, `"$DIR/name-$X.sh"`, `"$DIR"/{a,b}.sh` | Reported, whatever `except` holds: the file name is only known at run time |
| `"$DIR/build.sh"`, `"${DIR}"/build.sh`, `$DIR/build.sh`, `${{ github.action_path }}/build.sh` | Reported. `except: [[build.sh]]` passes all of them |
| `bash "$GITHUB_WORKSPACE/ci/bounded.sh"` with `except: [[bash, "$GITHUB_WORKSPACE/ci/bounded.sh"]]` | Pass for `$GITHUB_WORKSPACE`, `${GITHUB_WORKSPACE}`, `$GITHUB_ACTION_PATH`, and `${GITHUB_ACTION_PATH}` with exact source match (double-quoted or concatenated without unquoted splitting). Unquoted forms, `..`, other scripts, longer paths, mismatched `$VAR`/`${VAR}`, single-quoted literals, other variables, and steps, jobs, workflows, wrappers, or scripts that assign or unset that variable stay reported |
| `git status` with `except: [[git, status]]` | Pass. `git $VERB` is reported. So is `git -C dir status`; run that one under the wrapper |
| Text that does not parse as Bash | An `unanalyzable` diagnostic. Commands that did parse are still checked |

The first token of an `except` entry is a basename; a path is an options error.
It matches the text after the last `/`, bare or in `"…"` or `'…'`, when that text
is literal.
The folder may be a variable, a `${{ }}` expression or a substitution, whose own
commands are still checked. A launcher or shell under such a folder is read like
any other, but needs an entry itself: `"$DIR/env" timeout 5 x` passes with
`except: [[env]]`.
`except` names the command that runs, not a launcher that starts it: excepting
`sudo`, `xargs` or `bash` still reports what they are given. An entry for any
other command covers what that command starts, such as `find -exec`.

The rule reads every `run` step as Bash, whatever its `shell`, except for `\`
before a quote (above). Suppress or
narrow past steps written for PowerShell, Python or another language.

### `maxPerStep`

The rule goes through the step once and keeps the fewest and the most wrapped
commands that ran in turn before each command. A step over the limit gives one
result, on the first command over it:

- A **finding** when even the fewest is over the limit.
- An `unanalyzable` diagnostic when only the most is, shown as "1 or 2" below. Set
  `options.unanalyzable: ignore` to drop these.

It does not read conditions, so an optional command may or may not have run.

| Script | Count |
| --- | --- |
| `timeout 5 a; timeout 5 b`, also with a newline, `&&` or `\|\|` | 2. The second side of `\|\|` runs after the first one timed out |
| `if timeout 5 a; then timeout 5 b; else timeout 5 c; fi` | 2: the condition and one branch |
| `if [ -z "$X" ]; then timeout 5 a; exit; fi; timeout 5 b` | 1. `exit`, `return`, `break`, `continue` and `exec x` end a path. `exit` in `( )`, `$( )` or a pipe ends only that subshell |
| `case` arms | The largest arm. After `;&` the next arm may run too, and after `;;&` any later arm |
| `[ -n "$X" ] && timeout 5 a; timeout 5 b`, also with `if` or `cd x && …` | 1 or 2: `a` is optional |
| `timeout 5 a & timeout 5 b & wait` | 1. They run at the same time. A command after `wait` adds 1 |
| `timeout 5 a & wait "$!"; timeout 5 b` | 1 or 2: `wait` with an argument is not followed |
| `timeout 5 a \| timeout 5 b`, `timeout 5 a <(timeout 5 b)` | 1. They run at the same time |
| `timeout 5 a "$(timeout 5 b)"`, also in a here-document | 2. The substitution runs first |
| `for x in a "$B" {1..3}; do timeout 5 a; done` | 5: one for each item. A quoted variable is one item, a range counts up to 1000 |
| `for x in *.txt`, `$LIST`, `"$@"`, `{a,b}` or `${{ … }}`; `while`, `until`, `select`, `for (( ))`; `xargs timeout 5 a` | Any number: 1 is certain, more is possible |
| `[ "$X" = a ] && timeout 5 a; [ "$X" = b ] && timeout 5 b` | 1 or 2: conditions may exclude each other. The same in one list, `… \|\| [ "$X" = b ] && timeout 5 b` |
| `for i in 1 2 3; do if timeout 5 a; then break; fi; done`, also with `timeout 5 a && break` | 3: the command can fail in every round |
| `f() { timeout 5 a; }; f; f` | 2: a function counts where it is called, and not at all when it is not. One that calls itself has any number. Two with the same name give a diagnostic at most |
| `bash -c 'timeout 5 a; timeout 5 b'` | 2 |
| `trap 'timeout 5 a' EXIT` | Adds 1. It only may add 1 for another signal, a second `trap`, a `trap` in a loop or function, or a script with `&` or `exec x` |
| `timeout 60 bash -c '…'`, `timeout 9 timeout 5 a` | 1, whatever the script holds |

A branch that can never run still counts, such as `[ "$X" = b ]` inside
`[ "$X" = a ]`. A script that does not parse is not counted. Commands in `except`
do not count. Scripts that `shellFiles` selects are not steps, so they have no
limit.

### With `commands`

With both options, a command under the wrapper is checked exactly as the same
command without it: `timeout 5 tar -xf a` is checked by a `[tar]` entry, and
`timeout 5 bash -c 'kill -9 1'` by a `[kill]` entry. Without `requireWrapper`
the first is a `timeout` command only. An entry for the wrapper (`[timeout]`)
still reads the wrapper's own arguments.

One command gives one finding. When a wrapped command has a finding, the
findings of the wrapper's entry for that same command are dropped, and reappear
once the wrapped command is fixed. The finding names the wrapped command and its
line. A shell and a command in its script are separate commands, so `[dash]` and
`[tar]` entries can both report `timeout 5 dash -c 'tar -xf a'`.

The command is found through `timeout`/`gtimeout` options and duration, a
wrapper in a wrapper, the launchers and `-c` scripts above, and, when the
wrapper is itself `sudo`, `env`, `nohup`, `xargs` or `time`, that launcher's
options. `valueFlags`, `unlessAnyArgs` and `requireEnv` work as they do without
a wrapper.

Under the wrapper the rule also reads what it does not read without one: `trap`
actions, and `-c` scripts of `dash` and `ksh`.

Where the command cannot be found or read, the rule emits an `unanalyzable`
diagnostic:

- A dynamic command name, `eval`, or a `-c` script that cannot be read or
  parsed.
- A `trap` action, or a `mapfile -C` or `compgen -C` command, that cannot be
  read, or a script nested too deeply.
- A wrapper other than the ones above, when a later word names a `commands`
  entry, a shell or a launcher, or is only known at run time. Such a custom
  wrapper is never assumed to start its first argument.
- A `timeout` option the rule does not know, or an unquoted expansion as an
  option value or duration (`timeout $LIMIT tar`), under the same condition.
  Quote it: `timeout "$LIMIT" tar`.

As without a wrapper, a script file (`bash build.sh`, `. file`), a script on
standard input, and what `find -exec` starts are not read.

## Valid example

With the options above, explicit `--method GET` / `-X GET`, `?` inside a flag
value rather than the endpoint positional, `-c core.hooksPath=/dev/null`, and
commands not in the policy all pass:

```yaml
# .github/workflows/ci.yml
name: Release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: gh api --method GET -f x=1 repos/my-org/my-repo/labels
      - run: gh api -X GET -F per_page=100 -f "note=why?" repos/my-org/my-repo/labels
      - run: 'git -c core.hooksPath=/dev/null commit -m "chore: update"'
      - run: git status
```

## Counterexample

Missing `--method` with `-f`, a query string in the positional endpoint, and a
commit without `-c core.hooksPath=/dev/null` are all reported:

```yaml
# .github/workflows/ci.yml
name: Release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: gh api -f x=1 repos/my-org/my-repo/labels
      - run: gh api "repos/my-org/my-repo/labels?per_page=100"
      - run: 'git commit -m "chore: update"'
```

## Fix

Add the required flags directly to each command and move query parameters from
the positional endpoint into structured `-f` / `-F` fields with `--method GET`:

```yaml
# .github/workflows/ci.yml
name: Release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: gh api --method GET -f x=1 repos/my-org/my-repo/labels
      - run: gh api --method GET -F per_page=100 repos/my-org/my-repo/labels
      - run: 'git -c core.hooksPath=/dev/null commit -m "chore: update"'
```

For `requireWrapper`, start the command with the wrapper, or add it to
`except`:

```yaml
# .github/workflows/ci.yml
steps:
  - run: timeout 600 make build | timeout 60 tee build.log
```

For `maxPerStep`, also for its diagnostic, put the commands under one wrapper, or in
a step each:

```yaml
# .github/workflows/ci.yml
steps:
  - run: timeout 60 bash -c './fetch.sh && ./build.sh'
```

## Suppression

Use a YAML comment (or shell comment in files selected by `shellFiles`) on or
above the reported line, or at the top of the file:

- `# no-mistakes-disable-next-line github-actions-run-command-policy`
- `# no-mistakes-disable-line github-actions-run-command-policy`
- `# no-mistakes-disable-file github-actions-run-command-policy`

Directives apply to policy findings and unanalyzable diagnostics in readable files.

```yaml
# .github/workflows/ci.yml
steps:
  # no-mistakes-disable-next-line github-actions-run-command-policy -- reviewed fixture
  - run: gh api -f x=1 repos/my-org/my-repo/labels
  - run: 'git commit -m "chore: allow"' # no-mistakes-disable-line github-actions-run-command-policy
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` records a warning and runs at
  `max`.

### Unanalyzable inputs

- A selected workflow or action file that cannot be read produces a diagnostic
  at line 1. Invalid YAML produces a diagnostic at the parser's error location
  when available.
- If a test (`[[ ]]`), arithmetic expression (`(( ))`), or arithmetic loop
  header (`for (( ... ))`) does not parse as Bash, the rule reports
  "contains an unrecognized Bash expression".
- Nested command substitutions and literal shell scripts share a four-level limit.
  When the next body would exceed the limit, the rule reports at that
  substitution or script operand. Shallower commands and siblings continue to
  be checked.
- Dynamic command names (`$CMD ...`, `"$CMD" ...`, `${{ inputs.cmd }} ...`,
  `$DIR/$TOOL ...`, or a variable-prefixed path whose literal final segment
  matches a configured policy `command[0]`, a known shell such as `sh`/`bash`/
  `zsh`/`dash`/`ksh`/`fish`/`pwsh`, or a wrapper command such as `env`/`sudo`/
  `xargs`/`nohup`/`time`/`exec`/`command`),
  `eval`, dynamic `bash -c` / `sh -c` scripts, dynamic subcommands on a
  configured base command, unquoted word-splitting expansions before `--` on a matching
  command whose required arguments are absent, dynamic values on required flags
  (such as `--method "$METHOD"`), dynamic arguments that could match an
  `unlessAnyArgs` exemption when a policy would otherwise fail (such as
  `gh api -f x=1 "$ENDPOINT"` with `unlessAnyArgs: [graphql]`), a dynamic
  word that could expand to a configured flag (including an option-shaped word,
  and only when a requirement or exemption could still fail), to an inline `flag=value` or
  attached short form on a flag gate or requirement, or to a `valueFlags` entry
  that would consume the next exemption or flag, a dynamic word that could expand to
  `--` before a later required flag, a configured token whose text equals an
  expansion's source, a command substitution whose `)` sits
  inside quotes, an escaped closing `)` or a nested `$(...)` whose quotes would
  otherwise end the substitution, and
  unterminated quotes, expansions, or here-documents abstain from policy failure
  and emit a diagnostic governed by the effective unanalyzable policy.
- Variable-prefixed script paths whose final path segment is a literal matching
  no configured policy `command[0]`, known shell, or wrapper command (for
  example `$GITHUB_ACTION_PATH/build-images.sh`) abstain silently with no
  advisory.

## Related rules

- [`gh-api-argument-safety`](../docs/eslint-rules/gh-api-argument-safety.md) checks
  TypeScript and JavaScript `gh api` invocations in ESLint and Oxlint.
- [`github-actions-action-input-policy`](github-actions-action-input-policy.md)
  enforces required and banned `with:` inputs on configured `uses:` actions.
- [`github-actions-download-integrity`](github-actions-download-integrity.md)
  shares the same shell script parser for download verification.
- [`github-actions-script-expressions`](github-actions-script-expressions.md)
  rejects untrusted `${{ }}` interpolation in `run` scripts.

## Invalid UTF-8

Invalid UTF-8 bytes in workflow YAML, action YAML, or selected `shellFiles`
scripts are decoded lossily so definite command-policy violations in the same
file are still reported.
