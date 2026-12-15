import { mkdirSync, mkdtempSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import fg from "fast-glob";

const dir = mkdtempSync(join(tmpdir(), "merged-"));
mkdirSync(join(dir, "left", "a"), { recursive: true });
mkdirSync(join(dir, "left", "b"), { recursive: true });
mkdirSync(join(dir, "left", "data"), { recursive: true });
mkdirSync(join(dir, "right", "c"), { recursive: true });
symlinkSync(process.cwd(), join(dir, "right", "data"));
for (const name of ["left/a", "left/b", "right/c"]) {
  const sub = join(dir, name);
  symlinkSync(join(dirname(sub), "data"), join(sub, "alias"));
}
fg("left/a/alias/**/*.ts", { cwd: dir });
fg("left/b/alias/**/*.ts", { cwd: dir });
fg("right/c/alias/**/*.ts", { cwd: dir });

const stable = mkdtempSync(join(tmpdir(), "stable-alias-"));
mkdirSync(join(stable, "left", "data"), { recursive: true });
mkdirSync(join(stable, "right"), { recursive: true });
symlinkSync(process.cwd(), join(stable, "right", "data"));
for (const name of ["left", "right"]) {
  const selected = join(stable, name);
  let sub = selected;
  symlinkSync(join(sub, "data"), join(sub, "alias"));
}
fg("left/alias/**/*.ts", { cwd: stable });
fg("right/alias/**/*.ts", { cwd: stable });

const reassigned = mkdtempSync(join(tmpdir(), "reassigned-"));
mkdirSync(join(reassigned, "left"), { recursive: true });
mkdirSync(join(reassigned, "right", "data"), { recursive: true });
symlinkSync(process.cwd(), join(reassigned, "left", "data"));
let previous = join(reassigned, "left");
for (const name of ["left", "right"]) {
  const sub = join(reassigned, name);
  symlinkSync(join(previous, "data"), join(sub, "alias"));
  previous = sub;
}
fg("right/alias/**/*.ts", { cwd: reassigned });

const hoisted = mkdtempSync(join(tmpdir(), "hoisted-var-"));
mkdirSync(join(hoisted, "left"), { recursive: true });
mkdirSync(join(hoisted, "right", "data"), { recursive: true });
symlinkSync(process.cwd(), join(hoisted, "left", "data"));
for (const name of ["left", "right"]) {
  const selected = join(hoisted, name);
  if (name === "left") {
    var carried = selected;
  }
  if (carried) {
    symlinkSync(join(carried, "data"), join(selected, "alias"));
  }
}
fg("right/alias/**/*.ts", { cwd: hoisted });

const beforeInit = mkdtempSync(join(tmpdir(), "before-init-"));
mkdirSync(join(beforeInit, "left", "data"), { recursive: true });
mkdirSync(join(beforeInit, "right"), { recursive: true });
symlinkSync(process.cwd(), join(beforeInit, "right", "data"));
for (const name of ["left", "right"]) {
  const selected = join(beforeInit, name);
  const link = () => symlinkSync(join(deferred, "data"), join(deferred, "alias"));
  let deferred = selected;
  link();
}
fg("left/alias/**/*.ts", { cwd: beforeInit });
fg("right/alias/**/*.ts", { cwd: beforeInit });

const nested = mkdtempSync(join(tmpdir(), "nested-"));
mkdirSync(join(nested, "left", "a", "data"), { recursive: true });
mkdirSync(join(nested, "left", "b"), { recursive: true });
mkdirSync(join(nested, "right", "a", "data"), { recursive: true });
mkdirSync(join(nested, "right", "b", "data"), { recursive: true });
symlinkSync(process.cwd(), join(nested, "left", "b", "data"));
for (const side of ["left", "right"]) {
  const outer = join(nested, side);
  for (const leaf of ["a", "b"]) {
    const inner = join(outer, leaf);
    symlinkSync(join(inner, "data"), join(inner, "alias"));
  }
}
fg("left/a/alias/**/*.ts", { cwd: nested });
fg("left/b/alias/**/*.ts", { cwd: nested });
