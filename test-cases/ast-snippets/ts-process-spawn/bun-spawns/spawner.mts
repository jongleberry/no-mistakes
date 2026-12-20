import { spawn as bunSpawn, $ as bunShell } from "bun";
import BunDefault from "bun";
import * as BunNs from "bun";

Bun.spawn(["bun", "scripts/spawn-array.mts"]);
Bun.spawnSync({ cmd: ["bun", "run", "scripts/spawn-sync-obj.mts"] });
Bun.spawn(["bun", "scripts/spawn-cwd.mts"], { cwd: "apps/site" });
await Bun.$`NODE_ENV=test bun scripts/shell-direct.mts`;
await Bun.$`bun scripts/shell-cwd.mts`.quiet().cwd("apps/site");

bunSpawn(["bun", "scripts/imported.mts"]);
await bunShell`bun scripts/imported.mts`;
BunDefault.spawn(["bun", "scripts/imported.mts"]);
BunNs.spawnSync(["bun", "scripts/imported.mts"]);

const runSpawn = Bun.spawn;
runSpawn(["bun", "scripts/aliased.mts"]);
const { spawnSync: runSync, $ } = Bun;
runSync(["bun", "scripts/destructured.mts"]);
await $`bun scripts/destructured.mts`;
await Bun.$`bun ${"scripts/interpolated.mts"}`;
await Bun.$`bun ${`ignored scripts/interpolated.mts`}`;
await bunShell`bun ${"ignored scripts/interpolated.mts"}`.quiet();
