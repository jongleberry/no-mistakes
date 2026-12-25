---
section: migration
---

### `require-storybook-stories` reads a matching story in a skipped folder as unknown

[`require-storybook-stories`](../rules/require-storybook-stories.md) no longer says
that a component has no story when a skipped folder holds a file that matches
the story patterns. The result now follows `unanalyzable`, and its message names
the folder and the `filesystem.skipDirectories` entry. With `unanalyzable: advise`
or `ignore`, `check` can exit 0 where it exited 1. One matching story in any
skipped folder of the project, such as a test input under `fixtures`, is
enough: every component that nothing else covers then reads as unknown, also
one that has no story anywhere. Where the rule is advisory and uses
`baselineRatchet`, `check` exits 1 until `--write-baseline --allow-growth`
replaces the rows of the old findings. The
[saved example](../../test-cases/rules/require-storybook-stories/fixture/skipped-stories)
shows both kinds of folder.
