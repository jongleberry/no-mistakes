import { mkdtempSync, rmSync, symlinkSync, unlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import fg from "fast-glob";
import { globSync } from "tinyglobby";

const root = mkdtempSync(join(tmpdir(), "links-"));
symlinkSync(join(root, "live", "src"), join(root, "alias"));
symlinkSync("alias", join(root, "chain"));
symlinkSync(process.cwd(), join(root, "live"));
fg("alias/**/*.ts", { cwd: root });
function forwarded(cwd: string) {
  return fg("chain/**/*.ts", { cwd });
}
forwarded(root);
symlinkSync("../../outside", join(root, "nested", "bad"));
fg("nested/bad/**/*.ts", { cwd: root });

const safe = mkdtempSync(join(tmpdir(), "safe-"));
symlinkSync("data", join(safe, "alias"));
symlinkSync("../alias/child", join(safe, "nested", "local"));
symlinkSync("nested/local", join(safe, "chain"));
fg("**/*.ts", { cwd: safe });

function workspace(run: (dir: string) => void) {
  const dir = mkdtempSync(join(tmpdir(), "callback-"));
  try {
    run(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
workspace(dir => {
  symlinkSync(process.cwd(), join(dir, "link"));
  fg("**/*.ts", { cwd: dir });
});
workspace(dir => {
  fg("**/*.ts", { cwd: dir });
});

declare const flag: boolean;
declare const options: object;
const hidden = mkdtempSync(join(tmpdir(), "hidden-"));
symlinkSync(process.cwd(), join(hidden, ".secret"));
globSync("**/*.ts", { cwd: hidden, dot: flag });
globSync("**/*.ts", { cwd: hidden, dot: false });
globSync(join(hidden, "**/*.ts"), options);
const mixed = mkdtempSync(join(tmpdir(), "mixed-"));
symlinkSync(process.cwd(), join(mixed, "DATA"));
globSync("d*/*.ts", { cwd: mixed, caseSensitiveMatch: flag });
globSync("d*/*.ts", { cwd: mixed, caseSensitiveMatch: true });

const leaf = "src";
symlinkSync(`live/../${leaf}`, join(root, "folded"));
fg("folded/**/*.ts", { cwd: root });

function makeWorkspace() {
  const local = mkdtempSync(join(tmpdir(), "factory-"));
  symlinkSync(process.cwd(), join(local, "live"));
  return local;
}
const fromFactory = makeWorkspace();
symlinkSync("live", join(fromFactory, "alias"));
fg("alias/**/*.ts", { cwd: fromFactory });
fg("alias/**/*.ts", { cwd: makeWorkspace() });

function twice(run: (dir: string) => void) {
  const first = mkdtempSync(join(tmpdir(), "first-"));
  try {
    run(first);
  } finally {
    rmSync(first, { recursive: true, force: true });
  }
  const second = mkdtempSync(join(tmpdir(), "second-"));
  try {
    run(second);
  } finally {
    rmSync(second, { recursive: true, force: true });
  }
}
twice(dir => {
  symlinkSync(join(dir, "data"), join(dir, "internal"));
  fg("internal/**/*.ts", { cwd: dir });
});

symlinkSync(`../${leaf}`, join(safe, "nested", "folded"));
fg("nested/folded/**/*.ts", { cwd: safe });
twice(dir => {
  symlinkSync(process.cwd(), join(dir, "live"));
  for (const name of ["alias", "other"]) {
    for (const target of ["data", "live"]) {
      symlinkSync(join(dir, target), join(dir, name));
      globSync("alias/**/*.ts", { cwd: dir });
      unlinkSync(join(dir, name));
    }
  }
});
