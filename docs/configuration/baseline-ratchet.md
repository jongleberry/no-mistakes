# Check baseline ratchet

A baseline separates existing debt from new findings. New or stale entries fail
the gate so that a previously fixed problem cannot silently return under an old
allowance.

JSON Lines storage keeps each entry together during merges. Competing
changes to a count and its analysis scope surface as a conflict.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/baseline-ratchet.md)
