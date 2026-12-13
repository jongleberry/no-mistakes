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

const nested = mkdtempSync(join(tmpdir(), "nested-"));
const cwd = join(nested, "dir");
symlinkSync(process.cwd(), join(cwd, "live"), "dir");
await tiny([join(cwd, "live/a.txt"), "live/b.txt"], { cwd, followSymbolicLinks: false });
await tiny(["live/b.txt", join(cwd, "live/a.txt")], { cwd, followSymbolicLinks: false });
await tiny([join(cwd, "live/a.txt"), "other/b.txt"], { cwd, followSymbolicLinks: false });
await tiny(join(cwd, "live/name.txt"), { deep: 0 });
await tiny(join(cwd, "live/name.txt"), { cwd, deep: 0 });
await tiny(join(cwd, "live/name.txt"), { cwd, deep: 1 });
await tiny("l*e/*.txt", { cwd, globstar: false, ignore: ["live/**"] });
await tiny("l*e/*.txt", { cwd, ignore: ["live/**"] });

const deepRoot = mkdtempSync(join(tmpdir(), "dots-"));
symlinkSync(process.cwd(), join(deepRoot, ".data/live"), "dir");
await tiny(".data/**/*.txt", { cwd: deepRoot, ignore: ["**/live"] });
await tiny(".data/**/*.txt", { cwd: deepRoot, dot: true, ignore: ["**/live"] });
await tiny(".data/**/*.txt", { cwd: deepRoot, ignore: [".data/live"] });
