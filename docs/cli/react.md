# `no-mistakes react`

React analysis connects components to their render sites, stories and tests so
the impact of a component change is visible.

| Topic | Outcome |
| --- | --- |
| [react analyze](react-analyze.md) | Component analysis describes React component traits so reviewers can understand the responsibilities of a component before changing it. |
| [react check](react-check.md) | React checks identify components that violate declared policies. |
| [react usages](react-usages.md) | A component API change can affect render sites, stories and tests. |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react.md)

React analysis, checks and usage scans give existing paths precedence over
glob syntax. A real `app/[slug]/page.tsx` selects only that route, even when
`app/s/page.tsx` also exists. A misspelled filename in the route directory
fails so an empty result cannot hide the typo. A character class such as
`app/[ab]/page.tsx` can still match zero files when there is no literal
`[ab]` directory.
