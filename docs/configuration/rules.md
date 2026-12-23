# Rule Applications

A rule can apply to several scopes with different policies. Each application
identifies the code it governs and the behavior that produces a finding.

When a directory disappears, an application can keep excluding files that no
longer exist. A complete inventory lets the checker flag those stale exclusions
even when the rule itself finds no violations.

A rule that checks nothing looks the same as a rule that found nothing. So a
misspelled option stops the run, and so does an entry that has no target or
names test projects its rule never reads. A test project name that no
configuration declares gives a warning, because a runner config that cannot be
read may still declare it.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md)
