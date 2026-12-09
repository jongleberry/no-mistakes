For `github-actions-cache-key-policy`, list each portable cache path with its lockfile and
required key fragments such as `runner.os`, or list paths to ban entirely in `forbiddenPaths`
(with optional `forbiddenPathsMessage`). `rejectRestoreKeys` defaults to true and
`allowHashFiles` defaults to false. Set `forbidBroadHashFiles: true` to report broad literal
patterns in `key` and `restore-keys` on configured `actions/cache` steps (`setup-*`
`cache-dependency-path` and other actions are out of scope), and list intentional arguments
exactly in `allowedHashFilesPatterns`. A glob such as `**/widgets.lock` is allowed for the
basename of any configured cache's lockfile. `matrix.os` and `${{ 'runner.os' }}` do not satisfy
`runner.os`. The output named by the key must be a hash of the lockfile. The checksum command
must name that lockfile in the same simple command. A redirect after the closing `}` or `)` of
a brace group or parenthesized command applies to every command in the group that does not already redirect
standard output. `{ echo "digest=$digest"; } >& "$GITHUB_OUTPUT"` and
`{ echo "digest=$digest"; } &> "$GITHUB_OUTPUT"` count. Bash `{fd}>` and `{fd}>>` redirect an
allocated descriptor. A command with one of those redirects can still inherit the group's
standard output. `>&$fd` and numeric-fd duplications such as `>&3` are judged as before. A group with no redirect, or a redirect to another file, does not count.
The redirect is fixed before the body runs. Assignments inside a parenthesized command do not
affect later commands. A command after `;` on the same line is separate. A `;` inside a
nested group stays in that group. The closing `)` may share a line with the last command,
while `}` must be its own command. A later pipe discards
the group unless standard output is redirected to a file first. A pipe inside `$(...)` or
backticks stays in that substitution, and a standard-error redirect does not write the digest.
The last standard-output redirect is the destination. A digit run is a descriptor only as its
own word. `>=` sends standard output to a file named `=`. An unquoted heredoc counts only when
the command's last standard-output redirect, or the group's, is the output file.
A standalone `&` splits commands; an `&` in
`2>&1`, `>&2`, `&>`, `&>>`, or `<&` does not. A digit prefix and a quoted suffix are one word,
so `>&1"widgets.lock"` is the file `1widgets.lock`, not fd 1. A command ending in `&`, `>&`, `&>`, `2>&`, or `>`
has no redirect target, so that ending does not hide the lockfile. Reassignment
drops the proof unless the whole new value is a parameter expansion of that same variable.
Mixing that expansion with other text drops the proof. A `>`, `>>`, or non-numeric `>&` redirect
is required. `>&2`, `>& 2`, and `2>&1` are not writes. Single quotes do not expand. A suffix on the redirect word is part of the
filename, an escaped `$` is literal, and empty quotes do not make a single-quoted `$OUT`
expand. Joining `"$"` to a name is not an expansion. A local
composite `uses: ./...` counts when its declared output reads that proof. See the
rule reference.
