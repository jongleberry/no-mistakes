---
section: checks
---

### Wrapped runner folder flags and listed wrappers in process launches

A flag that changes the folder (`uv --directory`, `env -C`, `pnpm -C` or
`--dir`, `yarn --cwd`, `bunx --cwd`, `bun --cwd`) now moves the `process` edge
to the file in that folder behind common wrappers (`cross-env`, `dotenv`,
`env`, `npx`, `nice`, `time`, `timeout`, or an unlisted `--`-delimited wrapper
whose own flags do not take a path-like value) and in later commands after
shell operators (`&&`, `;`). An unreadable folder there (or a folder flag in a
later command after `cd` or `pushd`) reports `unreadable-launch-folder` and
drops the edge.

`spawn` and `execFile` arrays behind those listed wrappers (such as
`spawn("cross-env", ["A=1", "node", "server.mjs"])` or
`spawn("timeout", ["10", "./x.sh"])`) now produce a `process` edge too, so
[Forbidden dependencies](../rules/forbidden-dependencies.md) (which follows
`process` edges when `relationships` is omitted) can newly report them, and
test plans can select more tests. The
[saved example](../../test-cases/codebase-analysis/process-wrapped-folder-flag)
shows the wrapped forms.
