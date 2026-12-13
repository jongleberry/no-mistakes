import { glob, globSync, mkdtempSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import fg from "fast-glob";

const linked = mkdtempSync(join(tmpdir(), "linked-"));
const clean = mkdtempSync(join(tmpdir(), "clean-"));
symlinkSync(process.cwd(), join(linked, "checkout"), "dir");
await fg("**/*.json", { cwd: linked });
await fg("**/*.json", { cwd: linked, followSymbolicLinks: true });
await fg("**/*.json", { cwd: linked, followSymbolicLinks: false });
await fg("**/*.json", { cwd: clean });
await fg("*.json", { cwd: linked });

function walk(root) {
  return fg("**/*.json", { cwd: root });
}
await walk(linked);

glob("fixtures/*.json", () => {});
glob("src/*.json", () => {});
globSync("fixtures/*.json", () => {});
glob(join(import.meta.dirname, "assets/*.json"), () => {});

globSync("**/*.json", { cwd: linked });
globSync("**/*.json", { cwd: linked, followSymlinks: true });
await fg("other/**/*.json", { cwd: linked });
const internal = mkdtempSync(join(tmpdir(), "internal-"));
symlinkSync(join(internal, "data"), join(internal, "alias"), "dir");
await fg("**/*.json", { cwd: internal });
const done = () => {};
glob("fixtures/*.json", done);

globSync("checkout/*.json", { cwd: linked });
function flat(root) {
  return fg("*.json", { cwd: root });
}
await flat(linked);
function makeRoot() {
  return mkdtempSync(join(tmpdir(), "root-"));
}
const first = makeRoot();
const second = makeRoot();
symlinkSync(process.cwd(), join(first, "checkout"), "dir");
await fg("**/*.json", { cwd: first });
await fg("**/*.json", { cwd: second });
glob([join(clean, "*.json")], done);
glob(["fixtures/*.json"], done);
glob(["fixtures/*.json", "src/*.json"], done);
