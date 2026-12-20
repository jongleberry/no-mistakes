# `no-mistakes skill`

Print an agent skill's instructions (its skill file), or list the skills.

```sh
no-mistakes skill                          # one `name: description` line per skill
no-mistakes skill --format json            # { "skills": [{ "name", "description" }] }
no-mistakes skill postgresql-rules         # the full skill file, frontmatter included
no-mistakes skill queue-rules --format json  # { "name", "description", "text" }
```

Names are `no-mistakes` (this tool's usage skill) and each `*-rules` skill:
`code-hygiene-rules`, `dependency-rules`, `github-actions-rules`, `infra-rules`, `integrations-rules`,
`native-app-rules`, `observability-rules`, `playwright-rules`,
`postgresql-rules`, `queue-rules`, `react-rules`, `rollout-rules`,
`rust-rules`, `security-rules`, `testing-rules`, and `typescript-rules`. Run
`no-mistakes skill` for the current list; the descriptions say when to load
each one.

- Output is the skill text only: the `references/` files a skill links to are
  not printed. Read a skill first, then follow its links if the task needs them.
- An unknown name exits non-zero and prints the valid names to stderr. A
  `check` rule id (`postgres-no-offset`) is not a skill name; the command does
  not map rule ids to skills.
- `--format` is `text` (default) or `json`. Both print the same facts.
- The text is compiled into the binary from each skill's own file, so it
  matches the installed version. The command reads no files, takes no
  invocation lock, and works from any directory.
- Skip the command when the skill is already in your context.

Node API: `listSkills()` returns `{ skills }` and `getSkill({ name })` returns
`{ name, description, text }`. Both are async, take no invocation options, and
reject an unknown name with the same message as the CLI.
