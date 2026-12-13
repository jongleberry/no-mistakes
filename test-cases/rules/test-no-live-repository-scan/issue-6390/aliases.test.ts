import * as disk from "node:fs";
import { symlink as link, mkdtemp as make } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { glob as find } from "glob";
import { glob as tiny } from "tinyglobby";
import { globby } from "globby";
import { glob as fast } from "fast-glob";

const fresh = () => disk.mkdtempSync(join(tmpdir(), "scope-"));
const linked = fresh();
const clean = fresh();
const captured = () => linked;
await link(process.cwd(), join(linked, "live"), "dir");
await fast("**/*.txt", { cwd: captured() });
await fast("**/*.txt", { cwd: clean });
await globby("**/*.txt", { cwd: linked });
await globby("**/*.txt", { cwd: linked, followSymbolicLinks: false });
await tiny("**/*.txt", { cwd: linked });
await tiny("**/*.txt", { cwd: linked, followSymbolicLinks: false });
await find("**/*.txt", { cwd: linked });
await find("**/*.txt", { cwd: linked, follow: true });
const other = await make(join(tmpdir(), "promise-"));
await disk.promises.symlink(process.cwd(), join(other, "live"), "dir");
await fast("**/*.txt", { cwd: other });

function done() {}
disk.glob(["fixtures/*.txt"], done);
disk.glob(["fixtures/*.txt", "src/*.txt"], done);
disk.glob("fixtures/*.txt", function () {});
disk.glob("src/*.txt", function () {});
await disk.promises.glob("fixtures/*.txt", done).next();
function flat(root: string) {
  return fast("*.txt", { cwd: root });
}
await flat(linked);
