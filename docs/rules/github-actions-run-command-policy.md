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
patterns, and messages it wants to enforce.

A list of commands cannot say what a new, unlisted command must do. A repository
that wants every command bounded, for example by `timeout`, can require one
wrapper for all of them and list only the exceptions.

## What it catches

The rule checks commands in workflow steps, composite actions and selected
shell scripts. Findings identify calls that lack a required argument or put
a forbidden value in a positional argument. Commands outside the repository's
policy pass without a finding.
A command counts wherever the shell runs it, including the body of a one-line
function, a substitution in an unquoted here-document and a `bash -c` script
after other shell options, so a layout choice cannot hide a call. The same holds
for a command on the line of its `case` pattern (`a) x ;;`), and a pattern such
as `tar)` is not read as a `tar` command. An escaped
quote (`\"`, `\'`) is read as Bash reads it, so it neither hides the commands
after it nor turns quoted text into one. The same holds for the escaped `;` of
`find . -exec x {} \;&& y`, where `y` is checked. In a step whose shell may not
be a Bourne one, `\` escapes no quote. A step with
`shell: /usr/bin/env bash {0}` is read as Bash.
A `-c` script that only quotes its variables, as in `sh -c "echo \"$X\""`, is
checked too: its commands are written out. One that also expands something
outside those quotes is reported as dynamic and still checked, so the report does not hide the written commands.

With `requireWrapper`, every external command must start under the wrapper,
whether or not any entry names it. The rule follows what Bash runs: pipes,
`&&` and `||`, command substitutions, grouped commands, function bodies, conditions,
loops and literal `bash -c` scripts. Shell builtins and calls to functions the
script has defined pass, because a wrapper cannot start them. A command whose
name is only known at run time is reported, because nothing shows it is under
the wrapper.

An exception names a file, not a path, so it also holds where only the folder is
a variable: `"$GITHUB_ACTION_PATH/local.sh"` is how a composite action starts its
own script. When a variable may be part of the file name, no exception can apply.
For an operand after the command name (such as the script passed to `bash`), an
exception entry may also hold `$GITHUB_WORKSPACE`, `${GITHUB_WORKSPACE}`,
`$GITHUB_ACTION_PATH`, or `${GITHUB_ACTION_PATH}` followed by a path without
`..`, matching only that exact quoted source spelling when the runner-supplied
variable is not assigned, unset, or made uncertain by the workflow, job, step,
wrapper, or script.

A command entry may also set `requireEnv`. The rule uses parsed command facts,
not text search: for every matched invocation, each listed name must be visible
in the step's env mapping or inherited from the job or workflow env mapping.
A leading `NAME=value` shell assignment on the same command also satisfies it.
Dynamic or malformed env mappings make the result unanalyzable rather than
proving the variable absent. So does an earlier step in the same job that uses
an action or writes to `$GITHUB_ENV`, either of which can export the name. A
write made inside a script file that the step calls is not seen.

Bash comparisons such as `[[ "$code" == 204 || "$code" == 404 ]]` and arithmetic
such as `(( $count > 0 ))` use values as operands. A command substitution still
runs a command, so `(( $(git push) > 0 ))` checks `git push` against the configured
policy. The same distinction applies to arithmetic loop headers.

## Valid example

Under a policy requiring explicit HTTP methods and disabled commit hooks, explicit `--method GET` / `-X GET`, `?` inside a flag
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

## Required wrapper

With `timeout` required and `du` excepted, this step passes:

```yaml
# .github/actions/probe/action.yml
runs:
  using: composite
  steps:
    - shell: bash
      run: |
        cd dist
        timeout 60 tar -cf out.tar .
        du -sh out.tar
```

This one is reported twice, because `timeout` covers only the command it starts
and the substitution runs before it:

```yaml
# .github/actions/probe/action.yml
runs:
  using: composite
  steps:
    - shell: bash
      run: |
        timeout 5 cat names.txt | sort
        timeout 60 tar -cf "out-$(date +%s).tar" dist
```

A repository that sets both `commands` and `requireWrapper` keeps its argument
checks after putting commands under the wrapper: each entry also applies to the
command the wrapper starts, and one command gives one finding.

### More than one wrapped command in a step

A wrapper bounds one command. A step that starts two under `timeout 30` can take
60 seconds, although each command follows the policy. `maxPerStep` limits how many
wrapped commands a step can start one after another. It is off unless it is set,
because many steps start several on purpose. With `maxPerStep: 1`, the second step
is reported:

```yaml
# .github/actions/probe/action.yml
runs:
  using: composite
  steps:
    - shell: bash
      run: timeout 30 ./fetch.sh
    - shell: bash
      run: timeout 30 ./fetch.sh && timeout 30 ./build.sh
```

The rule follows the paths through the script and counts the longest one, because
that is the time the step has to be planned for:

- **Commands in a row add up**, with a newline, `;`, `&&` or `||`. The second side
  of `||` runs exactly when the first one failed, which includes a timeout, so
  both can use their whole limit.
- **A condition adds to its branch**, because it runs first. Of the branches of an
  `if` or the arms of a `case`, only one runs, so only the largest counts.
- **Nothing counts after an early `exit`.** A branch that sends a notice and exits
  does not add to the deploy below it.
- **Commands that run at the same time do not add up**: the sides of a pipe, and
  jobs started with `&`. What follows `wait` does add up.
- **A loop over a literal list counts once for each item.** `for shard in a b`
  starts its command twice.

Some numbers are not in the file: how many files `*.txt` matches, how often a
`while` loop runs, or whether an optional command ran before a plain one. When a
step goes over the limit only if such a guess is right, the rule does not call it a
violation.
It says that the step cannot be judged, and `options.unanalyzable` decides what
happens then. One wrapper around the whole part bounds it either way.

A shell script that `shellFiles` selects is not a step. The step that starts it
can bound all of it with one wrapper, so its commands are not counted.

## Related rules

- [`gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md) checks
  TypeScript and JavaScript `gh api` invocations in ESLint and Oxlint.
- [`github-actions-action-input-policy`](github-actions-action-input-policy.md)
  enforces required and banned `with:` inputs on configured `uses:` actions.
- [`github-actions-download-integrity`](github-actions-download-integrity.md)
  shares the same shell script parser for download verification.
- [`github-actions-script-expressions`](github-actions-script-expressions.md)
  rejects untrusted `${{ }}` interpolation in `run` scripts.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-run-command-policy.md)
