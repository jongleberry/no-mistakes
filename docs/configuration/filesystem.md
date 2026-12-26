# Filesystem Configuration

Discovery boundaries determine which files supply evidence. Excluding generated
directories reduces irrelevant results, but a skipped file cannot supply a
missing dependency. `filesystem.followBuildOutput` controls whether dependency
queries follow imports into tracked build-output folders (`build`, `coverage`,
`dist`, `target`), while `fixtures` stays followed automatically.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/filesystem.md)
