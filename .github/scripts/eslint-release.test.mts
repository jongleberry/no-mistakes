import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { prepare } from "./eslint-release.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = join(import.meta.dirname, "../..");
const name = "eslint-plugin-no-mistakes";
const dir = `packages/${name}`;
const manifest = `${dir}/package.json`;
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const save = (pkg) => writeFileSync(manifest, JSON.stringify(pkg));
const current = () => JSON.parse(readFileSync(manifest, "utf8"));

function repository(t) {
  const cwd = process.cwd();
  const temp = mkdtempSync(join(tmpdir(), "plugin-tags-"));
  t.after(() => {
    process.chdir(cwd);
    rmSync(temp, { recursive: true, force: true });
  });
  process.chdir(temp);
  git("init", "-q");
  git("config", "user.email", "test@example.org");
  git("config", "user.name", "test");
  mkdirSync(dir, { recursive: true });
  mkdirSync(".github/scripts", { recursive: true });
  copyFileSync(join(root, manifest), manifest);
  save({ ...current(), version: "0.118.0" });
  git("add", ".");
  git("commit", "-qm", "shared");
  git("tag", "v0.118.0");
}

test("only a change in the published plugin starts a new release", (t) => {
  repository(t);
  save({ ...current(), devDependencies: {} });
  assert.throws(() => prepare("patch"), /No published files/);
  copyFileSync(join(root, dir, "README.md"), `${dir}/README.md`);
  const tag = `${name}-v0.118.1`;
  const release = prepare("patch");
  assert.deepEqual(release, { version: "0.118.1", tag, previous: "v0.118.0" });
  assert.equal(current().version, release.version);
  assert.deepEqual(JSON.parse(readFileSync(".github/eslint-release.json", "utf8")), release);
  git("add", ".");
  git("commit", "-qm", "plugin");
  git("tag", tag);
  assert.deepEqual(prepare("major", release.version), { ...release, sha: git("rev-parse", "HEAD") });
  assert.equal(prepare("minor", "0.118.0").tag, "v0.118.0");
  assert.equal(current().version, release.version);
  assert.throws(() => prepare("major"), /No published files/);
  save({ ...current(), peerDependencies: { eslint: ">=10" } });
  assert.equal(prepare("minor").version, "0.119.0");
});

test("a Rust-only tag is never a plugin recovery point", (t) => {
  repository(t);
  assert.throws(() => prepare("minor", "v1"), /Expected a release version/);
  git("tag", "v0.119.0");
  assert.throws(() => prepare("patch", "0.119.0"), /Invalid manifest/);
  copyFileSync(join(import.meta.dirname, "eslint-release.mts"), ".github/scripts/eslint-release.mts");
  git("add", ".");
  git("commit", "-qm", "split");
  git("tag", "v0.120.0");
  assert.throws(() => prepare("patch", "0.120.0"), /Rust-only/);
});

test("one release lock, independent preparation, checks and publication", () => {
  const { jobs, concurrency } = readWorkflow(join(root, ".github/workflows/release.yml"));
  assert.equal(concurrency.group, "release");
  assert.equal(jobs.prepare.if, "inputs.package == 'rust'");
  assert.doesNotMatch(jobs.prepare.steps.find((s) => s.id === "bump").run, /--recursive/);
  const plugin = jobs["check-eslint"];
  assert.equal(plugin.permissions.contents, "read");
  assert.equal(plugin.steps.find((s) => s.name === "Checkout").with["persist-credentials"], false);
  assert.doesNotMatch(JSON.stringify(plugin), /RELEASE_APP/);
  const bun = plugin.steps.findIndex((s) => s.uses?.startsWith("oven-sh/setup-bun@"));
  const tests = plugin.steps.findIndex((s) => s.run?.includes("pnpm exec vitest run"));
  assert.ok(bun >= 0 && bun < tests);
  const smoke = plugin.steps.find((s) => s.id === "smoke").run;
  assert.match(smoke, /cd "\$RUNNER_TEMP\/eslint-release"\s+npm exec/);
  const push = jobs["prepare-eslint"];
  assert.equal(push.needs, "check-eslint");
  assert.doesNotMatch(JSON.stringify(push), /pnpm|npm exec/);
  assert.match(push.steps.find((s) => s.id === "commit").run, /git write-tree/);
  assert.equal(plugin.if, "inputs.package == 'eslint'");
  assert.doesNotMatch(JSON.stringify(plugin), /cargo|rust-toolchain/);
  assert.equal(jobs["publish-eslint"].needs, "prepare-eslint");
  assert.deepEqual(jobs["github-eslint"].needs, ["prepare-eslint", "publish-eslint"]);
});

test("Rust recovery reads the shared tag without bumping or publishing the plugin", (t) => {
  repository(t);
  copyFileSync(manifest, "package.json");
  git("add", ".");
  git("commit", "-qm", "root version");
  git("tag", "-f", "v0.118.0");
  const { jobs } = readWorkflow(join(root, ".github/workflows/release.yml"));
  const script = jobs.prepare.steps.find((s) => s.id === "bump").run;
  execFileSync("bash", ["-c", script], {
    env: { ...process.env, RESUME_VERSION: "0.118.0", GITHUB_OUTPUT: "outputs" },
  });
  assert.equal(readFileSync("outputs", "utf8"), `release-sha=${git("rev-parse", "HEAD")}\nversion=0.118.0\n`);
  assert.equal(current().version, "0.118.0");
});
