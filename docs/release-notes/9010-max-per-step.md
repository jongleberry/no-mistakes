---
section: migration
---

### Limit wrapped commands per step

`github-actions-run-command-policy` has a new option,
`requireWrapper.maxPerStep`. It limits how many
[wrapped commands run one after another in a step](../rules/github-actions-run-command-policy.md#more-than-one-wrapped-command-in-a-step),
because their time limits add up. It is off unless it is set.
