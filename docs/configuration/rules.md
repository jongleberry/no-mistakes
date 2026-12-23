# Rule Applications

A rule can apply to several scopes with different policies. Each application
identifies the code it governs and the behavior that produces a finding.

When a directory disappears, an application can keep excluding files that no
longer exist. A complete inventory lets the checker flag those stale exclusions
even when the rule itself finds no violations.

A rule that checks nothing looks the same as a rule that found nothing. So a
misspelled option stops the run, and an entry that selects no code gives a
warning. The warning does not fail the check, because the code it passed
yesterday has not changed.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md)
