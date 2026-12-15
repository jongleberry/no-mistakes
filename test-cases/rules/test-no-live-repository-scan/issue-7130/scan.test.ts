import { mkdtempSync, symlinkSync, unlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import fg from "fast-glob";

const dir = mkdtempSync(join(tmpdir(), "previous-"));
symlinkSync(process.cwd(), join(dir, "left", "data"));
let previous;
for (const name of ["left", "right"]) {
  const sub = join(dir, name);
  if (previous) symlinkSync(join(previous, "data"), join(sub, "alias"));
  previous = sub;
}
fg("right/alias/**/*.ts", { cwd: dir });

const other = mkdtempSync(join(tmpdir(), "parents-"));
for (const name of ["a", "b", "c", "d", "e"]) {
  const sub = join(other, name);
  for (const link of ["one", "two", "three", "four"]) {
    symlinkSync(process.cwd(), join(dirname(sub), link));
    fg("**/*.ts", { cwd: other });
    unlinkSync(join(dirname(sub), link));
  }
}
