import { globSync as packageGlobSync } from "glob";
import { realpathSync } from "node:fs";
import { join } from "node:path";

const disabled = undefined;
const unknownFlag = process.env.MATCH_BASE === "yes";

packageGlobSync("fixtures", { cwd: process.cwd() });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: false });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: null as unknown as boolean });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: 0 as unknown as boolean });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: "" as unknown as boolean });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: undefined });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: disabled });
packageGlobSync(["fixtures"], { cwd: process.cwd(), matchBase: undefined });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: true });
packageGlobSync(["fixtures"], { cwd: process.cwd(), matchBase: true });
packageGlobSync("fixtures", { cwd: process.cwd(), matchBase: unknownFlag });

function spreadScan(options: { matchBase?: boolean }) {
  if (options.matchBase) {
    return packageGlobSync("fixtures", { ...options, cwd: process.cwd() });
  }
  packageGlobSync("fixtures", { ...options, cwd: process.cwd(), matchBase: false });
  return packageGlobSync("fixtures", { ...options, cwd: process.cwd(), matchBase: undefined });
}
spreadScan({});

const knownSpread = { matchBase: true };
packageGlobSync("fixtures", { ...knownSpread, cwd: process.cwd() });
const withoutMatchBase = { dot: true };
packageGlobSync("fixtures", { ...withoutMatchBase, cwd: process.cwd() });

packageGlobSync(join(import.meta.dirname, "fixtures/*.json"));
packageGlobSync(join(realpathSync("assets"), "fixtures/*.json"));
