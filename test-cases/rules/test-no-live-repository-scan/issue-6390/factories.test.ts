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
