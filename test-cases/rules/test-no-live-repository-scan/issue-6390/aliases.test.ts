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

function deep(root: string) {
  return fast("*.txt", { cwd: root, baseNameMatch: true });
}
await deep(linked);
await fast("*.txt", { cwd: linked, baseNameMatch: true, followSymbolicLinks: false });
await globby("*.txt", { cwd: linked, baseNameMatch: true });
await find("*.txt", { cwd: linked, matchBase: true, follow: true });
await tiny("live", { cwd: linked, expandDirectories: false });
await tiny("live", { cwd: linked, expandDirectories: true });
disk.globSync("live", { cwd: linked });
disk.globSync(".", { cwd: linked, followSymlinks: true });
disk.globSync("live/sub/*.txt", { cwd: linked });
disk.glob([join(linked, "**/*.txt")], done);
disk.glob(join(linked, "**/*.txt"), () => {});
disk.glob([join(linked, "live/*.txt")], done);

await find("./*.txt", { cwd: linked, matchBase: true, follow: true });
await fast("./sample.txt", { cwd: linked, baseNameMatch: true });
await globby("./*.txt", { cwd: linked, baseNameMatch: true, expandDirectories: false });
await find(["./*.txt"], { cwd: linked, matchBase: true, follow: true });
await find(["*.txt"], { cwd: linked, matchBase: true, follow: true });
await tiny("live", { cwd: linked, expandDirectories: false, followSymbolicLinks: false });
await tiny("other", { cwd: linked, expandDirectories: false });
await tiny("l*e", { cwd: linked, expandDirectories: false });
await tiny("*.txt", { cwd: linked, expandDirectories: false });
await tiny("name.txt", { cwd: join(linked, "live"), expandDirectories: false, followSymbolicLinks: false });
await tiny("live/name.txt", { cwd: linked, expandDirectories: false, followSymbolicLinks: false });
await tiny("live/**", { cwd: linked, followSymbolicLinks: false });
