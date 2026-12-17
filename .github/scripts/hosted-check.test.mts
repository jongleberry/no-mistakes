import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { build, FLAGS } from "./hosted-check-build.mts";
import { summarize } from "./hosted-check-metrics.mts";
import { measure } from "./hosted-check.mts";

test("hosted-check CLI entrypoints, summarize, build, and measure cover native execution paths", async (t) => {
  const badHosted = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "hosted-check.mts"), "invalid"],
    { encoding: "utf8" },
  );
  assert.equal(badHosted.status, 1);
  assert.match(badHosted.stderr, /Usage: hosted-check\.mts/);

  const badBuild = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "hosted-check-build.mts")],
    { encoding: "utf8" },
  );
  assert.notEqual(badBuild.status, 0);

  const badRefs = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "hosted-check-refs.mts"), "invalid-compiler"],
    { encoding: "utf8" },
  );
  assert.notEqual(badRefs.status, 0);

  const work = mkdtempSync(path.join(tmpdir(), "hosted-check-cov-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));

  const summaryDir = path.join(work, "summary");
  mkdirSync(summaryDir, { recursive: true });
  assert.throws(() => summarize(summaryDir), /Incomplete samples/);
  assert.ok(readFileSync(path.join(summaryDir, "summary.json"), "utf8").length > 0);

  const buildSource = path.join(work, "source");
  const buildTarget = path.join(work, "target");
  const buildOut = path.join(work, "build-out");
  mkdirSync(buildTarget, { recursive: true });
  mkdirSync(path.join(buildSource, "crates/no-mistakes/src"), { recursive: true });
  writeFileSync(
    path.join(buildSource, "crates/no-mistakes/Cargo.toml"),
    readFileSync(path.join(import.meta.dirname, "../../crates/no-mistakes/Cargo.toml"), "utf8"),
  );
  writeFileSync(path.join(buildSource, "crates/no-mistakes/src/lib.rs"), "pub fn ok() {}\n");
  writeFileSync(path.join(buildSource, "crates/no-mistakes/src/main.rs"), "fn main() {}\n");
  const commitSha = "a".repeat(40);
  const treeSha = "b".repeat(40);
  const fakeRun = (cmd, args) => {
    if (cmd === "git" && args[1] === "HEAD") return commitSha;
    if (cmd === "git" && args[1] === "HEAD^{tree}") return treeSha;
    if (cmd === "rustc")
      return "rustc 1.90.0 (abcd 2026-01-01)\nrelease: 1.90.0\nhost: x86_64-unknown-linux-gnu";
    if (cmd === "cargo" && args[0] === "-V") return "cargo 1.90.0";
    return "";
  };
  build(
    "dependencies",
    buildSource,
    buildOut,
    {
      compiler: "1.90.0",
      baseline: { commit: commitSha, tree: treeSha },
    },
    "baseline",
    fakeRun,
    { ...FLAGS, RUSTUP_TOOLCHAIN: "1.90.0", CARGO_TARGET_DIR: buildTarget },
  );

  if (process.platform === "linux") {
    const fixture = path.join(work, "fixture");
    const artifact = path.join(work, "artifact");
    const out = path.join(work, "measure-out");
    const fakeBin = path.join(work, "bin");
    mkdirSync(
      path.join(fixture, "node_modules/no-mistakes/node_modules/no-mistakes-linux-x64-gnu/bin"),
      { recursive: true },
    );
    mkdirSync(fakeBin, { recursive: true });
    writeFileSync(
      path.join(fixture, "package.json"),
      JSON.stringify({ name: "fixture", version: "1.0.0" }),
    );
    writeFileSync(path.join(fixture, ".no-mistakes.yml"), "rules: []\n");
    writeFileSync(
      path.join(fixture, "node_modules/no-mistakes/package.json"),
      JSON.stringify({ name: "no-mistakes", version: "0.1.0", main: "index.js" }),
    );
    writeFileSync(
      path.join(fixture, "node_modules/no-mistakes/index.js"),
      "module.exports = {};\n",
    );
    writeFileSync(
      path.join(
        fixture,
        "node_modules/no-mistakes/node_modules/no-mistakes-linux-x64-gnu/package.json",
      ),
      JSON.stringify({ name: "no-mistakes-linux-x64-gnu", version: "0.1.0" }),
    );
    const launcherBin = path.join(
      fixture,
      "node_modules/no-mistakes/node_modules/no-mistakes-linux-x64-gnu/bin/no-mistakes",
    );
    writeFileSync(launcherBin, "#!/bin/sh\necho 0.1.0\n");
    chmodSync(launcherBin, 0o755);
    writeFileSync(path.join(fakeBin, "pnpm"), "#!/bin/sh\nexit 0\n");
    chmodSync(path.join(fakeBin, "pnpm"), 0o755);
    const gitEnv = {
      ...process.env,
      GIT_AUTHOR_NAME: "test",
      GIT_AUTHOR_EMAIL: "test@example.com",
      GIT_COMMITTER_NAME: "test",
      GIT_COMMITTER_EMAIL: "test@example.com",
    };
    spawnSync("git", ["init", "-q"], { cwd: fixture, env: gitEnv });
    spawnSync("git", ["add", "package.json", ".no-mistakes.yml"], { cwd: fixture, env: gitEnv });
    spawnSync("git", ["commit", "-q", "-m", "init"], { cwd: fixture, env: gitEnv });
    const fixtureTree = spawnSync("git", ["rev-parse", "HEAD^{tree}"], {
      cwd: fixture,
      encoding: "utf8",
    }).stdout.trim();
    const refs = {
      schemaVersion: 1,
      repository: "jongleberry/no-mistakes",
      compiler: "1.90.0",
      baseline: {
        kind: "release",
        ref: "refs/tags/v0.1.0",
        commit: commitSha,
        tree: treeSha,
        release: {
          id: 1,
          tag: "v0.1.0",
          endpoint: "repos/jongleberry/no-mistakes/releases/latest",
          url: "https://github.com/jongleberry/no-mistakes/releases/tag/v0.1.0",
        },
      },
      candidate: {
        kind: "main",
        ref: "refs/heads/main",
        commit: commitSha,
        tree: treeSha,
      },
    };
    for (const variant of ["baseline", "candidate"]) {
      const dir = path.join(artifact, variant);
      mkdirSync(dir, { recursive: true });
      const bin = path.join(dir, "no-mistakes");
      const probe = path.join(dir, "cpu-probe");
      writeFileSync(bin, "#!/bin/sh\necho 0.1.0\n");
      writeFileSync(probe, "#!/bin/sh\necho 2\n");
      chmodSync(bin, 0o755);
      chmodSync(probe, 0o755);
      const binSha = createHash("sha256").update(readFileSync(bin)).digest("hex");
      const probeSha = createHash("sha256").update(readFileSync(probe)).digest("hex");
      writeFileSync(
        path.join(dir, "provenance.json"),
        JSON.stringify({
          schemaVersion: 1,
          variant,
          commit: commitSha,
          tree: treeSha,
          compiler: "1.90.0",
          rustc: "rustc 1.90.0",
          cargo: "cargo 1.90.0",
          command: "cargo build --release",
          features: "default (including mermaid-validation)",
          lto: "fat",
          codegenUnits: 1,
          buildJobs: 1,
          rustflags: "-D warnings",
          binarySha256: binSha,
          cpuProbeSha256: probeSha,
          refs,
        }),
      );
    }
    const prevPath = process.env.PATH;
    process.env.PATH = `${fakeBin}:${prevPath}`;
    try {
      await measure(fixture, artifact, out, 1, fixtureTree);
    } finally {
      process.env.PATH = prevPath;
    }
    assert.ok(
      readFileSync(path.join(out, "candidate.sample.json"), "utf8").includes(
        '"variant": "candidate"',
      ),
    );
  }
});

test("measurement scopes leftover process cleanup to the consumer fixture", () => {
  const source = readFileSync(path.join(import.meta.dirname, "hosted-check.mts"), "utf8");
  assert.match(source, /fixturePath: fixture/);
});
