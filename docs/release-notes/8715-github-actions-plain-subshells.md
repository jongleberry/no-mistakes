---
section: checks
---

### Plain subshells in GitHub Actions steps

The shared Actions shell command reader now drops the parentheses of a plain
subshell, so the closing `)` no longer stays on the last argument. This affects
[`github-actions-run-command-policy`](../rules/github-actions-run-command-policy.md),
[`github-actions-download-integrity`](../rules/github-actions-download-integrity.md),
[`github-actions-env-policy`](../rules/github-actions-env-policy.md),
[`github-actions-no-insta-snapshot-updates`](../rules/github-actions-no-insta-snapshot-updates.md)
and
[`github-actions-workflow-script-paths`](../rules/github-actions-workflow-script-paths.md).
Commands such as `(cd dist && tar -cf ../a.tar --verbose)` no longer trigger
missing-argument findings, while `(cd dist && git push)` and
`(cargo insta accept)` are now reported as findings instead of being missed or
advisories. `github-actions-workflow-script-paths` also restores the working
directory after a plain subshell in Bash steps (including subshells containing
`${{ ... }}` expressions), so a relative script such as `./build.sh` after
`(cd scripts && true)` now resolves from the repository root and can newly fail
if missing there, and keeps an outer `if`/`while`/`until` open after
`if ( ... )`.
