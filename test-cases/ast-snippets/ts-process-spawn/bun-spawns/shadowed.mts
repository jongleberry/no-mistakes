import { Bun as FakeBun } from "./fake-bun.mts";

function shadowedLocal() {
  const Bun = {
    spawn(_cmd: unknown) {},
    spawnSync(_cmd: unknown) {},
    $(_strings: TemplateStringsArray) {},
  };
  Bun.spawn(["bun", "scripts/spawn-array.mts"]);
  Bun.spawnSync({ cmd: ["bun", "scripts/spawn-sync-obj.mts"] });
  Bun.$`bun scripts/shell-direct.mts`;
}

function shadowedParam(Bun: typeof FakeBun) {
  Bun.spawn(["bun", "scripts/spawn-array.mts"]);
}

shadowedLocal();
shadowedParam(FakeBun);
FakeBun.spawn(["bun", "scripts/spawn-array.mts"]);
FakeBun.spawnSync(["bun", "scripts/spawn-sync-obj.mts"]);
FakeBun.$`bun scripts/shell-direct.mts`;
