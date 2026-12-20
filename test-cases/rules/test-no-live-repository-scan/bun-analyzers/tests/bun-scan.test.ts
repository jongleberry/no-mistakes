import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeEach, test } from "vitest";
import { spawn as bunSpawn, spawnSync as bunSpawnSync, $ as bunShell, env as bunEnv } from "bun";
import BunDefault from "bun";
import { Bun as FakeBun } from "./fake-bun";

declare const unknownOpts: Record<string, unknown>;
declare const unknownDir: string;
declare const extraFlag: string;

const fixtureRoot = join(import.meta.dirname, "fixtures");
const tmpRoot = mkdtempSync(join(tmpdir(), "bun-scan-"));

// Live subprocess findings via global Bun
Bun.spawn(["widget-audit", "check"]);
Bun.spawnSync(["widget-audit", "check"]);
Bun.spawn({ cmd: ["widget-audit", "check"] });
Bun.spawnSync({ cmd: ["widget-audit", "check"], cwd: process.cwd() });
await Bun.$`widget-audit check`;
await Bun.$`widget-audit ${"check"} ${extraFlag}`;

// Live subprocess findings via bun module imports
bunSpawn(["widget-audit", "check"]);
bunSpawnSync(["widget-audit", "check"]);
await bunShell`widget-audit check`;

// Live subprocess findings via local aliases of global Bun
const runSpawn = Bun.spawn;
runSpawn(["widget-audit", "check"]);
const { spawnSync: runSpawnSync } = Bun;
runSpawnSync(["widget-audit", "check"]);

// Unresolved root advisories
Bun.spawn(["widget-audit", "check"], unknownOpts);
await Bun.$`widget-audit check`.cwd(unknownDir);

// Allowed bounded subprocess calls
Bun.spawn(["widget-audit", "check"], { cwd: fixtureRoot });
Bun.spawn({ cmd: ["widget-audit", "check"], cwd: tmpRoot });
await Bun.$`widget-audit check`.cwd(fixtureRoot);
await Bun.$`cd fixtures && widget-audit check`;

// Counter-fixtures: shadowed and foreign Bun bindings stay quiet
function shadowedLocal() {
  const Bun = {
    spawn(_cmd: string[]) {},
    spawnSync(_cmd: string[]) {},
    $(_strings: TemplateStringsArray) {},
    env: { SAFE_ROOT: fixtureRoot },
  };
  Bun.spawn(["widget-audit", "check"]);
  Bun.spawnSync(["widget-audit", "check"]);
  Bun.$`widget-audit check`;
  readdirSync(Bun.env.SAFE_ROOT);
}

function shadowedParam(Bun: { spawn(cmd: string[]): void }) {
  Bun.spawn(["widget-audit", "check"]);
}

shadowedLocal();
shadowedParam(FakeBun);
FakeBun.spawn(["widget-audit", "check"]);
FakeBun.spawnSync(["widget-audit", "check"]);
FakeBun.$`widget-audit check`;

// Bun.env reads: unwritten env vars report; owned env write passes
function readOwnedDir() {
  return readdirSync(Bun.env.OWNED_DIR);
}

beforeEach(() => {
  Bun.env.OWNED_DIR = mkdtempSync(join(tmpdir(), "bun-scan-"));
});

test("owned bun env", () => {
  readOwnedDir();
});

test("unwritten bun env", () => {
  readdirSync(Bun.env.UNWRITTEN_DIR);
  readdirSync(bunEnv.IMPORTED_UNWRITTEN_DIR);
  readdirSync(BunDefault.env.DEFAULT_UNWRITTEN_DIR);
});

// Interpolated separators are data. Only the authored separator starts a command.
await Bun.$`echo ${"x; widget-audit check"}`;
await bunShell`echo "${'x"; widget-audit check'}"`;
await Bun.$`${"widget-audit check"}`;
await Bun.$`echo ${"it's safe"}; ${"widget-audit"} ${"check"}`;

import { spawn as nodeSpawn } from "node:child_process";
import { command } from "./fake-bun";
declare const dynamicCommand: string[];
Bun.spawn(dynamicCommand);
Bun.spawnSync({ cmd: command });
nodeSpawn(command[0], command.slice(1));
nodeSpawn("widget-preview", ["serve"]);
Bun.spawn(["widget-preview", "serve"]);
