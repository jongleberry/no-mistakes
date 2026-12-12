# `zsh-readonly-parameter`

## Why and when

Zsh reserves `status` as its read-only exit status. Code that uses the name as a
variable can fail with a read-only variable error in zsh.
Enable this rule for scripts run or sourced with zsh.

## What it catches

The finding points to the line that assigns or declares `status`. The rule
recognizes direct assignments and parameter declarations with `local`,
`typeset`, or `declare`. Function declarations and queries in `typeset -f`
mode use a separate namespace.
Only `status` is checked. Other read-only zsh parameters stay out until each is
verified against the zsh parameter manual (`zshparam`). Scripts embedded in a
workflow `run:` block are not scanned, whatever the step's `shell:`. Move the
script to a file and list it in `options.files`.
It checks the name `status` from the [zsh parameter manual](https://zsh.sourceforge.io/Doc/Release/Parameters.html#Parameters-Set-By-The-Shell).
It uses lexical command positions and skips nested substitutions and
here-document bodies, including bodies introduced with ANSI-C quoted
delimiters. It keeps combined output redirects and adjacent file descriptor
prefixes in the same command.

## Counterexample

```zsh
report() {
  local status=$?
  status=$(collect)
}
```

## Valid example

Reading `status` is valid.

```zsh
print -r -- "$status"
```

A local declaration with `-h` hides the special parameter through the end of
its brace-delimited function body. An ordinary brace group shares that scope.
At file scope or with `-g`, the `-h` attribute can affect later localization.
Assignments to the active special parameter still fail.

## Related rules

[`bash-empty-array-nounset`](bash-empty-array-nounset.md) covers empty array
expansions in scripts targeting older Bash releases.
[`shellcheck-runner`](shellcheck-runner.md) integrates ShellCheck diagnostics
with `check`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/zsh-readonly-parameter.md).
