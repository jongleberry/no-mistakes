# pnpm-workspace-hoisted-child

Saved pnpm workspace fixture verifying that when a transitive dependency
(`child`) under a declared parent (`parent`) updates in `pnpm-lock.yaml`, both
a test reaching `parent` and a test importing the publicly hoisted `child`
directly are selected without emitting `package-dependency-untraceable`.
