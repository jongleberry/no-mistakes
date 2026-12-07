# pnpm-workspace-direct-bump

Saved pnpm workspace fixture verifying that bumping a direct dependency
(`parent`) in a workspace package's `package.json` and moving both `parent` and
its transitive dependency `child` in `pnpm-lock.yaml` traces through `parent`'s
importers to the Vitest test without emitting `package-dependency-untraceable`
for `child`.
