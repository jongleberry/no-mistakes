For `github-actions-script-expressions`, a selected workflow or composite
action that cannot be read (including invalid UTF-8) follows `unanalyzable`:
`report` by default, `advise`, or `ignore`. Invalid YAML and inputs whose
source locations or expression shape cannot be analyzed remain definite
findings under every policy. Invalid UTF-8 diagnostics point to the first
invalid byte's line, and cached bytes preserve suppression directives. Other
read failures use line 1; configure exclusions when the file is unavailable.
