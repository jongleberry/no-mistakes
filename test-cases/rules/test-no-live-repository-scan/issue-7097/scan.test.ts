import { mkdtempSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import fg from "fast-glob";

const dir = mkdtempSync(join(tmpdir(), "links-"));
symlinkSync(process.cwd(), join(dir, "right", "data"));
for (const name of ["left", "right"]) {
  const sub = join(dir, name);
  symlinkSync(join(sub, "data"), join(sub, "alias"));
}
fg("left/alias/**/*.ts", { cwd: dir });
fg("right/alias/**/*.ts", { cwd: dir });
