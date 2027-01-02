# lockfile diff

A lockfile diff identifies packages that changed between two dependency
resolutions. It makes transitive updates visible even when manifests stayed the
same.

When a requested revision is unavailable, the command fails because it cannot
establish which packages changed. A lockfile present in only one of two valid
revisions still shows all its packages as added or removed. In a partial Git
clone, `--base` prints one short note on stderr that Git may download missing
objects without changing stdout.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/lockfile.md)
