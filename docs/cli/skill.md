# skill

An agent that never loads a `no-mistakes` skill misses the tool's graph
commands and the rules its reviewers enforce. The command puts a skill's text
in front of the agent without a plugin install or a filesystem search: the
text ships inside the binary, so it always matches the installed version. The
top-level `--help` ends with the same pointer, so an agent that only reads help
still finds it.

The command prints one skill's `SKILL.md`, or lists the skills with their
one-line descriptions. A name that is not a skill (a `check` rule id such as
`postgres-no-offset`, for example) fails with the list of valid names rather
than guessing a match. Rule ids belong to `check`; skills group many rules by
topic. It never waits for the invocation lock, because it reads no repository.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/skill.md)
