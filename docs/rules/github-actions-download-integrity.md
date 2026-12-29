# `github-actions-download-integrity`

When a step runs `${{ matrix.command }}`, the rule checks each distinct
literal command in the matrix, including `include` rows. For example, a row
that pipes `curl` into `sh` needs the same integrity check as an inline
pipeline. A literal download beside the command is reported once across rows.

A standalone `curl` request that sends data to an API and leaves the response
on standard output needs no checksum. This covers POST, PUT, PATCH and DELETE,
including requests implied by `--data`, `--form` or `--upload-file`. A GET
still counts as a download, including `curl -G -d key=value URL`.
Each `-T` covers one URL. The rule keeps checking a command with more URLs
than upload files because a later transfer can download an artifact.

The rule still checks responses written with `-o`, `-O` or shell redirection,
captured by command substitution, or piped to another command. This includes
a pipeline around a command group and output redirected earlier by `exec >file`.
A subshell `( ... )` inherits its parent’s output, but its own `exec >file`
ends at the closing parenthesis. A brace group `{ ...; }` shares the current
shell, so its redirect persists after the group. A pipeline stage keeps its
own redirects local.

Calls inside shell functions stay in scope because the caller can save or
execute the function’s output. Defining a function with an `exec` redirect
leaves the surrounding shell’s output unchanged. A call or brace group with
its own stdout redirect restores the caller’s destination on return.

After `"$DIR/setup.sh"`, a send-only curl stays exempt because the external
program cannot redirect its parent’s stdout. After `"$setup"`, the command
could be a shell function that redirects stdout. At either effort level the
rule routes that send through `unanalyzable`, as it does when a redirect
depends on an `if` branch, an `elif` condition, a `case` arm, a loop body or
the right side of `&&` or `||`. This also applies to a function defined on
one of those paths. An `if` statement always evaluates its first condition,
so `if exec >out; then :; fi` saves subsequent responses.

Within a loop body or case arm, a later send after `exec >out` still writes
to the file. In `cd d && exec >out && curl -d x URL`, reaching the curl also
requires the redirect to have run. The destination becomes uncertain after
the body or chain ends.

An unquoted parameter in `exec $cmd >out` can disappear, leaving a redirect
in the current shell. Adjacent parameters in `exec $a$b >out` and an empty
command substitution in `exec $(printf '') >out` can do the same. The rule
treats those destinations as uncertain. Unquoted `$*`, `$@` and `$!` can
also disappear, including next to another expansion. Both `"$cmd"` and
`$cmd""` keep an argument even when it is empty. A download still needs
verification in either case.

Unknown options can change
where a response goes, so the rule keeps checking the request when it cannot
establish the option roles. For example,
`curl -X POST https://example.invalid/build | bash` runs the response.

## Why and when

Use this rule when a workflow, composite action, or explicitly selected shell
source downloads bytes with `curl` or `wget`. An http(s) URL can change between
runs, so a later step can execute or unpack different bytes than the author read. The
rule is opt-in. Listing it is what turns it on. Product defaults do not enable
it, and it is not part of a recommended or strict preset.

At the default `max` effort, the rule reports only a download it can judge.
A URL it cannot resolve is not a finding. That silence means the URL was not
followed, not that the download is safe. Low effort uses the explicit
[unanalyzable policy](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-download-integrity.md#effort) for supported downloader calls with indirect URLs.

## What it catches

The rule scans step `run` bodies in `.github/workflows/*.{yml,yaml}` (a file
in a subdirectory is not a workflow GitHub runs) and `runs.steps` in composite
actions (`.github/actions/**/action.{yml,yaml}` whose `runs.using` is
`composite`). Other action kinds are ignored. `defaults.run` is not a step
script.

It flags `curl`, `wget`, or a configured helper when an argument is an
`http://` or `https://` URL. `sudo`, `env`, `xargs`, and a shell prefix
(`if`, `!`, `(`, `{`, `time`, `exec`) do not hide that command, and
`if ! sha256sum -c` still counts as a check. An escaped quote (`\"`, `\'`) is
a literal character, as in Bash, so it does not hide a later download. A step
for PowerShell, `cmd` or a runner that may be Windows keeps `\` as written, so
`"C:\tools\"` ends where it says. A finding is skipped when any of these is true:

- with `strictSequencing: false`, the same `run` body or selected shell source
  runs `sha256sum -c` (or `--check`, including a short
  cluster such as `-cw`) or `shasum -a 256 -c` (also `-a256` and `--check`).
  A `$(...)` or backtick written directly in the check command stops it
  counting; one inside its `<(...)` does not
- the host, after stripping a port and any login prefix, is trusted
- the URL path is a checksum file (`.sha256`, `.sha256sum`, `.sha512`,
  `.sha512sum`, `SHA256SUMS`, `SHA256SUMS.txt`, `SHA512SUMS`, or
  `SHA512SUMS.txt`)
- a reasoned `# integrity-check: skip reason=<slug>` matches the selected annotation scope

The shell also runs commands written inside other commands, which is how a
remote install script is usually run, so those downloads are judged the same
way: `$(...)`, backticks, `<(...)`, `>(...)`, and the literal `-c` script of
`bash`, `sh`, or `zsh`. A checksum command in them counts as a check of the
step, except inside `<(...)` or `>(...)`: the shell ignores that status, so it
covers only the downloads in the same substitution. Four levels of nesting are
read, and a deeper script that names a downloader is reported as unanalyzable. A
`-c` script that the outer shell expands first, such as
`bash -c "$SCRIPT"`, is not known, so only its substitutions are read. Quoted
text that only mentions a download and quoted here-document bodies are not
commands. A script passed to another program, such as `docker run`, is not
read.

Only a shell that runs a form has it read: a backtick is a substitution in a
Bourne shell, an escape in PowerShell, and plain text in a `python` or `cmd`
step. A Bourne shell started through `env`, as in
`shell: /usr/bin/env bash {0}`, counts as one. PowerShell steps have `$(...)`
and `-c` scripts read, and so does a step with no `shell` on a runner that is
not known, since both possible shells run them. A step whose `shell` comes from an expression has none of the three read,
because judging text that may never run reports downloads that do not happen.
`<(...)` and `>(...)` are read in both of those cases.

`wget` also downloads what its input file lists, so the literal URLs that a lone
`echo` or `printf` prints into `-i <(...)` or `--input-file=<(...)` are judged.
A list built by more than one command, or fed on standard input such as
`< <(...)`, is not read.

```sh
bash <(curl -fsSL https://example.invalid/install.sh)    # reported
sh -c "$(curl -fsSL https://example.invalid/install.sh)" # reported
sudo bash -c 'curl -fsSL https://example.invalid/a | sh' # reported
echo 'run: curl https://example.invalid/a'               # silent: text
```

`<slug>` starts with a letter or digit and then uses letters, digits, `_`, or
`-`. The comment may be a shell comment in the `run` body, a trailing YAML
comment on a `run` line, or a YAML comment on the line immediately above the
step item.

At max effort, each whole-line uppercase assignment is considered independently.
A name must be assigned exactly once in the step or selected script, before its
use. Literal values may use single quotes, double quotes, or a bare token.
`$NAME` and `${NAME}` are replaced outside single quotes. Multiple different
names no longer prevent expansion. Repeated assignments or observed writes,
including `read`, `export`, and `unset`, prevent recovery of that name; they do
not discard an unrelated stable binding. Commands that can write unknown names,
such as `eval` or sourcing another script, prevent a binding proof.
Lowercase names and declarations such as `export URL=...` are not recovered as
whole-line literal bindings.

A partly literal value can establish its URL host when the prefix before the
first `$` already contains a complete `http://host/` or `https://host/` authority
and path boundary. The dynamic path remains dynamic and cannot establish a
checksum-file exception:

```sh
BASE_URL="https://example.invalid/v${VERSION}"
FIRST_URL="https://example.invalid/first.tgz"
SECOND_URL="https://example.invalid/second.tgz"
curl "${BASE_URL}/tool.tgz"
curl "$FIRST_URL"
wget "$SECOND_URL"
```

All three downloads above are reported without verification. A checksum check
or a configured trusted host still exempts them. A dynamic scheme, host, or
port does not establish a host and is not judged at max effort:

```sh
BASE_URL="https://${HOST}/v1"
curl "${BASE_URL}/tool.tgz"
```

Shell word splitting and dynamic argument roles cannot establish a URL proof;
quote variable URL operands. Assignment-looking text inside comments or
here-document data is not a binding. Assignment substitution preserves
here-document delimiters and bodies. The scanner skips each body in opener
order and checks downloads after the last terminator. An unterminated here-document
is not judged. `<<<` and `<<` inside `$((...))` are not here-documents. The rule
does not eval the shell.

At max effort in Bourne-style steps, a literal HTTP(S) URL in the step’s `env`
map can also bind `"$NAME"` or `"${NAME}"` as a complete downloader URL argument
(including `--url="$NAME"`). An unquoted `$NAME` or `${NAME}` that is the whole
shell word binds the same way (`curl -o tool.tgz ${TOOL_URL}`,
`wget -O tool.tgz $TOOL_URL`). An unquoted value that contains whitespace stays
unresolved, because the shell word-splits it. An unquoted value that contains
`*`, `?`, or a `[` closed by a later `]` stays unresolved, because the shell
pathname-expands it. A lone `[`, or a `]` with no `[`, still binds. Those
glob characters inside a quoted expansion still bind. A composition such
as `$BASE/$FILE` or `${NAME}.tgz`, an unquoted `--url=$NAME`, and a command
whose option slots contain other unquoted expansions stay unresolved, because
word splitting could change which word is the URL. Explicit or inherited
unsupported shells do not use step-env resolution, nor does an implicit
shell on a known Windows runner.
Otherwise, an omitted effective `shell` uses the scanner’s Bourne-style
assumption. Unresolved runner expressions leave the effective shell unknown
and do not enable step-env resolution without an explicit supported shell.
Single-quoted shell variables remain literal. Values containing
GitHub expressions or shell expansion stay unresolved; job and workflow env
maps are not evaluated. A shell reassignment leaves the original step binding
unresolved. Plain literal output or header bindings can coexist with the URL
binding when the downloader’s URL argument role remains statically known.
Literal binding data is never allowed to create shell commands; values that
would introduce shell syntax remain unresolved.

A host that is still `$`, `` ` ``, or `${{ }}` after that expansion is not
judged. A literal untrusted host is judged even when the path still contains
`$`, because the path is then not a proven checksum file. Flow-style steps the
line scan cannot place are reported on line 1. Rewrite anchors, aliases, and flow style into ordinary
block-style `run` bodies when a finding lands on line 1 and the download is
not on that line.

## Valid example

Verify the bytes in the same step, or download a checksum file from an
untrusted host. Trusted hosts may stay unverified.

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: |
          curl -fsSL https://example.invalid/tool.tgz -o tool.tgz
          curl -fsSL https://example.invalid/tool.tgz.sha256 -o tool.tgz.sha256
          sha256sum -c tool.tgz.sha256
      - env:
          TOOL_URL: https://example.invalid/tool.tgz
        run: |
          curl -fsSL "$TOOL_URL" -o tool.tgz
          sha256sum -c tool.tgz.sha256
      - run: curl https://api.github.com/repos/example/tool
      - run: |
          # integrity-check: skip reason=vendor-tarball
          curl -fsSL https://example.invalid/vendor.tgz -o vendor.tgz
```

A composite action uses the same `run` shape:

```yaml
runs:
  using: composite
  steps:
    - shell: bash
      run: |
        curl -fsSL https://example.invalid/tool.tgz -o tool.tgz
        sha256sum -c tool.sha256
```

## Counterexample

This step downloads an untrusted tarball and never checks the bytes:

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: curl -fsSL https://example.invalid/tool.tgz -o tool.tgz
```

A literal step env binding is also unsafe without verification at max effort:

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - env:
          TOOL_URL: https://example.invalid/tool.tgz
        run: curl -fsSL "$TOOL_URL" -o tool.tgz
```

## Related rules

[`github-actions-pinned-hash`](github-actions-pinned-hash.md) pins action code.
[`github-actions-script-expressions`](github-actions-script-expressions.md)
rejects untrusted expressions inside scripts.
[`github-actions-checkout-credentials`](github-actions-checkout-credentials.md)
rejects a persisted write token. This rule judges http(s) downloads in
`run` bodies and explicitly selected shell sources.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-download-integrity.md).
