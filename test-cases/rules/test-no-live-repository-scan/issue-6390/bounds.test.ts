import { mkdtempSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { glob as tiny } from "tinyglobby";

const root = mkdtempSync(join(tmpdir(), "bounds-"));
symlinkSync(process.cwd(), join(root, "live"), "dir");
await tiny("L*E", { cwd: root, caseSensitiveMatch: false });
await tiny("L*E", { cwd: root });
await tiny("l*e", { cwd: root, expandDirectories: false, ignore: ["live"] });
await tiny("l*e", { cwd: root, ignore: ["other"] });
await tiny("l*e", { cwd: root, deep: 0 });
await tiny("l*e", { cwd: root, deep: 1 });
await tiny("live/name.txt", { cwd: root, deep: 0 });
await tiny("live/name.txt", { cwd: root, deep: 1, ignore: ["live"] });
await tiny(["live/a.txt", "other/b.txt"], { cwd: root, followSymbolicLinks: false });
await tiny(["live/a.txt", "live/b.txt"], { cwd: root, followSymbolicLinks: false });
await tiny(["other/b.txt", "live/a.txt"], { cwd: root });
await tiny(["live/a.txt", "other/b.txt"], { cwd: root, ignore: ["live"] });
await tiny("**/*.txt", { cwd: root, ignore: ["live/**"] });

const hidden = mkdtempSync(join(tmpdir(), "hidden-"));
symlinkSync(process.cwd(), join(hidden, ".hidden"), "dir");
await tiny("*", { cwd: hidden });
await tiny("*", { cwd: hidden, dot: true });
await tiny(".h*", { cwd: hidden });
await tiny("**/*.txt", { cwd: hidden });
await tiny("**/*.txt", { cwd: hidden, dot: true });
