import { mkdtempSync as create, symlinkSync as link, globSync } from "node:fs";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { glob as fast } from "fast-glob";
import { glob as tiny } from "tinyglobby";
import { globby } from "globby";
import { glob as find } from "glob";

function fresh() {
  const local = create(join(tmpdir(), "box-"));
  const alias = local;
  return alias;
}
const dirty = fresh();
link(process.cwd(), join(dirty, "live"), "dir");
await fast("**/*.txt", { cwd: fresh() });
await fast("**/*.txt", { cwd: dirty });

const choose = function (flag: boolean) {
  const first = fresh();
  if (flag) return first;
  const second = create(join(tmpdir(), "other-"));
  return second;
};
const selected = choose(process.env.FLAG !== undefined);
link(process.cwd(), join(selected, "live"), "dir");
await tiny("**/*.txt", { cwd: choose(false) });
await tiny("**/*.txt", { cwd: selected });

const mixed = () => {
  const local = create(join(tmpdir(), "mixed-"));
  return process.env.FLAG ? local : dirty;
};
await globby("**/*.txt", { cwd: mixed() });
function captured() {
  if (process.env.FLAG) return dirty;
  return fresh();
}
await find("**/*.txt", { cwd: captured(), follow: true });

const bundle = () => {
  const root = create(join(tmpdir(), "object-"));
  return { root, sibling: fresh() };
};
const { root: objectRoot, sibling } = bundle();
link(process.cwd(), join(objectRoot, "live"), "dir");
globSync("live/*.txt", { cwd: bundle().root });
globSync("live/*.txt", { cwd: sibling });
globSync("live/*.txt", { cwd: objectRoot });
const { root: another } = bundle();
globSync("live/*.txt", { cwd: another });

const asyncRoot = async () => {
  const local = await mkdtemp(join(tmpdir(), "async-"));
  return local;
};
const asyncDirty = await asyncRoot();
link(process.cwd(), join(asyncDirty, "live"), "dir");
await fast("**/*.txt", { cwd: await asyncRoot() });
await fast("**/*.txt", { cwd: asyncDirty });

function linkedInside() {
  const local = fresh();
  link(process.cwd(), join(local, "live"), "dir");
  return local;
}
await fast("**/*.txt", { cwd: linkedInside() });

function alternatives() {
  const left = fresh();
  const right = create(join(tmpdir(), "right-"));
  return process.env.FLAG ? left : right;
}
const one = alternatives();
link(process.cwd(), join(one, "live"), "dir");
await fast("**/*.txt", { cwd: alternatives() });
await fast("**/*.txt", { cwd: one });

const pair = bundle();
link(process.cwd(), join(pair.root, "live"), "dir");
globSync("live/*.txt", { cwd: pair.root });
globSync("live/*.txt", { cwd: pair.sibling });
const saved = () => ({ root: dirty });
globSync("live/*.txt", { cwd: saved().root });

function nested(flag: boolean) {
  const local = fresh();
  if (flag) return process.env.FLAG ? local : fresh();
  return fresh();
}
const branch = nested(true);
link(process.cwd(), join(branch, "live"), "dir");
await fast("**/*.txt", { cwd: nested(true) });
await fast("**/*.txt", { cwd: branch });

const uncertain = () => process.env.FLAG ? fresh() : process.cwd();
await fast("**/*.txt", { cwd: uncertain() });

const base = choose(true);
const same = base;
link(join(base, "data"), join(same, "alias"), "dir");
await fast("**/*.txt", { cwd: base });
const independent = choose(false);
link(join(base, "data"), join(independent, "alias"), "dir");
await fast("**/*.txt", { cwd: independent });

function scan(pattern: string) {
  return fast(pattern, { cwd: choose(true) });
}
await scan("**/*.txt");
function scanNode(pattern: string) {
  return globSync(pattern, { cwd: alternatives() });
}
scanNode("**/*.txt");
function linkedScan(pattern: string) {
  return fast(pattern, { cwd: selected });
}
await linkedScan("**/*.txt");
function unsafeScan(pattern: string) {
  return tiny(pattern, { cwd: choose(false) });
}
await unsafeScan("../*.txt");

const a = fresh();
const b = fresh();
const pick = () => process.env.FLAG ? a : b;
const first = pick();
const second = pick();
link(join(first, "data"), join(second, "alias"), "dir");
await fast("**/*.txt", { cwd: second });

function wrapped() {
  const local = choose(true);
  return local;
}
const wrapper = wrapped();
link(join(wrapper, "data"), join(wrapper, "alias"), "dir");
await tiny("**/*.txt", { cwd: wrapper });
function mixedScan(pattern: string) {
  return fast(pattern, { cwd: captured() });
}
await mixedScan("**/*.txt");

function explicit(pattern: string) {
  return globSync(pattern, { cwd: selected });
}
explicit("live/*.txt");
function shallow(pattern: string) {
  return globSync(pattern, { cwd: selected });
}
shallow("*.txt");
function noFollow(pattern: string) {
  return fast(pattern, { cwd: selected, followSymbolicLinks: false });
}
await noFollow("live/*.txt");
function cleanNoFollow(pattern: string) {
  return fast(pattern, { cwd: selected, followSymbolicLinks: false });
}
await cleanNoFollow("**/*.txt");

const leftRoot = fresh();
const rightRoot = fresh();
const select = (flag: boolean) => flag ? leftRoot : rightRoot;
function separate() {
  const from = select(true);
  const to = select(false);
  return { from, to };
}
const split = separate();
link(join(split.from, "data"), join(split.to, "alias"), "dir");
await fast("**/*.txt", { cwd: split.to });

const inside = fresh();
const otherInside = fresh();
const getInside = (flag: boolean) => flag ? inside : otherInside;
function together() {
  const from = getInside(true);
  const to = from;
  return { from, to };
}
const combined = together();
link(join(combined.from, "data"), join(combined.to, "alias"), "dir");
await fast("**/*.txt", { cwd: combined.to });

const fixed = fresh();
function location() {
  if (process.env.FLAG) return join(fixed, "a");
  return join(fixed, "b");
}
link(join(fixed, "data"), location(), "dir");
await fast("**/*.txt", { cwd: fixed });
const separateRoot = fresh();
function crossLocation() {
  if (process.env.FLAG) return join(fixed, "a2");
  return join(separateRoot, "b2");
}
link(join(fixed, "data"), crossLocation(), "dir");
await fast("**/*.txt", { cwd: separateRoot });

function bothArgs(root: string, pattern: string) {
  return globSync(pattern, { cwd: root });
}
bothArgs(selected, "live/*.txt");
function childArgs(root: string, pattern: string) {
  return globSync(pattern, { cwd: join(root, "live") });
}
childArgs(selected, "*.txt");
function globArgs(pattern: string) {
  return find(pattern, { cwd: selected, follow: false });
}
await globArgs("live/*.txt");
function tinyArgs(pattern: string) {
  return tiny(pattern, { cwd: selected, followSymbolicLinks: false });
}
await tinyArgs("live/*.txt");

function outer(root: string) {
  function scan(unused: string, pattern: string) {
    return globSync(pattern, { cwd: root });
  }
  return scan(selected, "live/*.txt");
}
outer(fresh());
function outerLinked(root: string) {
  function scan(unused: string, pattern: string) {
    return globSync(pattern, { cwd: root });
  }
  return scan(fresh(), "live/*.txt");
}
outerLinked(selected);
function paired(root: string, pattern: string) {
  return globSync(pattern, { cwd: root });
}
paired(selected, "*.txt");
paired(fresh(), "live/*.txt");

function depthZero(pattern: string) {
  return tiny(pattern, { cwd: selected, deep: 0, followSymbolicLinks: false });
}
await depthZero("live/name.txt");
function depthOne(pattern: string) {
  return tiny(pattern, { cwd: selected, deep: 1, followSymbolicLinks: false });
}
await depthOne("live/name.txt");
function forwardedDepth(root: string, pattern: string) {
  return tiny(pattern, { cwd: root, deep: 0, followSymbolicLinks: false });
}
await forwardedDepth(selected, "live/name.txt");
function ignored(pattern: string) {
  return tiny(pattern, { cwd: selected, ignore: ["live/**"] });
}
await ignored("**/*.txt");

function recursive(root: string, pattern: string, repeat: boolean): string[] {
  if (repeat) return recursive(root, "*.txt", false);
  return globSync(pattern, { cwd: root });
}
recursive(fresh(), "*.txt", true);
function recurseLinked(root: string, pattern: string, repeat: boolean): string[] {
  if (repeat) return recurseLinked(root, "live/*.txt", false);
  return globSync(pattern, { cwd: root });
}
recurseLinked(selected, "*.txt", true);
function swap(root: string, other: string, pattern: string, repeat: boolean): string[] {
  if (repeat) return swap(other, root, "live/*.txt", false);
  return globSync(pattern, { cwd: root });
}
swap(fresh(), selected, "*.txt", true);

function defaultLinked(pattern: string, repeat: boolean, root = selected): string[] {
  if (repeat) return defaultLinked("live/*.txt", false, root);
  return globSync(pattern, { cwd: root });
}
defaultLinked("*.txt", true);
function defaultClean(pattern: string, repeat: boolean, root = fresh()): string[] {
  if (repeat) return defaultClean("live/*.txt", false, root);
  return globSync(pattern, { cwd: root });
}
defaultClean("*.txt", true);
function overridden(pattern: string, root = selected) {
  return globSync(pattern, { cwd: root });
}
overridden("live/*.txt", fresh());
function omitted(pattern: string, root = selected) {
  return globSync(pattern, { cwd: root });
}
omitted("live/*.txt");
function options(pattern: string, { root = selected }: { root?: string }) {
  return globSync(pattern, { cwd: root });
}
options("live/*.txt", {});
function throughDefault(pattern: string, initial: string, root = initial) {
  return globSync(pattern, { cwd: root });
}
throughDefault("live/*.txt", selected);

import { scanDefault as listDefault, scanClean } from "./default-roots.mjs";
listDefault("live/*.txt");
scanClean("live/*.txt");

const literalRoot = fresh();
link(process.cwd(), join(literalRoot, "live"), "dir");
function lookup(pattern = join(literalRoot, "live")) {
  return globSync(pattern);
}
lookup();
function traverse(pattern = join(literalRoot, "live", "*.txt")) {
  return globSync(pattern);
}
traverse();
function suppliedPattern(pattern: string) {
  return globSync(pattern);
}
suppliedPattern(join(literalRoot, "live"));
function suppliedTraversal(pattern: string) {
  return globSync(pattern);
}
suppliedTraversal(join(literalRoot, "live", "*.txt"));
function defaultCwd(root = literalRoot) {
  return globSync("live/*.txt", { cwd: root });
}
defaultCwd();
function objectPattern({ pattern = join(literalRoot, "live") }: { pattern?: string }) {
  return globSync(pattern);
}
objectPattern({});
function tinyLiteral(pattern = join(literalRoot, "live")) {
  return tiny(pattern, { expandDirectories: false });
}
await tinyLiteral();
function deepPattern(pattern = join(literalRoot, "**", "*.txt")) {
  return fast(pattern);
}
await deepPattern();

function unrelated(pattern: string) {
  return globSync(pattern, { followSymlinks: true });
}
unrelated(join(literalRoot, "other*", "*.txt"));
function matching(pattern: string) {
  return globSync(pattern, { followSymlinks: true });
}
matching(join(literalRoot, "l*", "*.txt"));
globSync("l?ve/*.txt", { cwd: literalRoot, followSymlinks: true });
globSync("l?ne/*.txt", { cwd: literalRoot, followSymlinks: true });
globSync("other*/**/*.txt", { cwd: literalRoot, followSymlinks: true });
globSync("l*/**/*.txt", { cwd: literalRoot, followSymlinks: true });
function absoluteBase(pattern: string) {
  return find(pattern, { matchBase: true, follow: true });
}
await absoluteBase(join(literalRoot, "*.txt"));
function bareBase(pattern: string) {
  return find(pattern, { cwd: literalRoot, matchBase: true, follow: true });
}
await bareBase("*.txt");
await find(join(literalRoot, "*.txt"), { matchBase: true, follow: true });
await fast(join(literalRoot, "*.txt"), { baseNameMatch: true });
await globby(join(literalRoot, "*.txt"), { baseNameMatch: true });
await fast("other*/*.txt", { cwd: literalRoot });
await globby("other*/*.txt", { cwd: literalRoot });
await find("other*/*.txt", { cwd: literalRoot, follow: true });
await fast("l*/*.txt", { cwd: literalRoot });
await globby("l*/*.txt", { cwd: literalRoot });
await find("l*/*.txt", { cwd: literalRoot, follow: true });

const nestedRoot = fresh();
link(process.cwd(), join(nestedRoot, "group", "live"), "dir");
globSync("g*/other*/*.txt", { cwd: nestedRoot, followSymlinks: true });
globSync("g*/l*/*.txt", { cwd: nestedRoot, followSymlinks: true });
globSync("g*/*.txt", { cwd: nestedRoot, followSymlinks: true });
globSync("g*/**/*.txt", { cwd: nestedRoot, followSymlinks: true });

await fast("other*/*.txt", { cwd: literalRoot, baseNameMatch: true });
await fast("other*/*.txt", { cwd: literalRoot, baseNameMatch: true, followSymbolicLinks: false });
await fast("other*/*.txt", { cwd: literalRoot, baseNameMatch: true, deep: 1 });
await fast("other*/*.txt", { cwd: literalRoot, baseNameMatch: true, ignore: ["live/**"] });
await fast("safe/other*/*.txt", { cwd: literalRoot, baseNameMatch: true });
await globby("other*/*.txt", { cwd: literalRoot, baseNameMatch: true });
await find("other*/*.txt", { cwd: literalRoot, matchBase: true, follow: true });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: false });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, followSymbolicLinks: false });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, deep: 1 });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, deep: 2 });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, ignore: ["live/**"] });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: ["**/.ignore"] });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: "safe/**/.ignore" });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: "live/.ignore" });
function scanIgnored(pattern: string) {
  return globby(pattern, { cwd: literalRoot, gitignore: true });
}
await scanIgnored("other*/*.txt");

await fast("**/*.txt", { cwd: literalRoot, ignore: ["live/"] });
await fast("**/*.txt", { cwd: literalRoot, ignore: ["live/**"] });
await fast("**/*.txt", { cwd: literalRoot, ignore: ["live"] });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, ignore: ["live/"] });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: ["**/.ignore", "!live/**"] });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: ["**/.ignore", "!live/"] });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: ["live/*.ignore", "!live/**"] });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, deep: 0 });
await globby("other*/*.txt", { cwd: literalRoot, gitignore: true, deep: 1, followSymbolicLinks: false });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: "live/.ignore", followSymbolicLinks: false });
await globby("other*/*.txt", { cwd: nestedRoot, gitignore: true, deep: 1 });
await globby("other*/*.txt", { cwd: nestedRoot, gitignore: true, deep: 2 });
await globby("other*/*.txt", { cwd: nestedRoot, gitignore: true, deep: 3 });

await globby(["/sample/src/*.txt", "other*/*.txt"], { cwd: literalRoot, gitignore: true, deep: 1 });
await globby(["other*/*.txt", "/sample/src/*.txt"], { cwd: literalRoot, gitignore: true, followSymbolicLinks: false });
await fast("**/*.txt", { cwd: literalRoot, ignore: ["./live/**"] });
await fast("**/*.txt", { cwd: literalRoot, ignore: ["./live/"] });
await globby("**/*.txt", { cwd: literalRoot, ignore: ["live/"] });
await globby("**/*.txt", { cwd: literalRoot, ignore: ["./live/"] });
await globby("**/*.txt", { cwd: literalRoot, ignore: ["live/"], expandDirectories: false });
await globby("**/*.txt", { cwd: literalRoot, ignore: ["live/"], gitignore: true });
await globby("other*/*.txt", { cwd: literalRoot, ignoreFiles: ["**/.ignore", "!./live/**"] });

await globby("l*/*.txt", { cwd: literalRoot, ignore: ["live/"] });
await globby("l*/*.txt", { cwd: literalRoot, ignore: ["live/**/"] });
await globby("l*/*.txt", { cwd: literalRoot, ignore: ["./live/**/"] });
await globby("l*/*.txt", { cwd: literalRoot, ignore: ["live/*/"] });
await globby("l*/*.txt", { cwd: literalRoot, ignore: ["./live/**"] });
await fast("l*/*.txt", { cwd: literalRoot, ignore: ["live/**/"] });
