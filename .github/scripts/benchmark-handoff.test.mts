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

const script = path.join(import.meta.dirname, "benchmark-handoff.sh");
const fixtures = path.join(import.meta.dirname, "../../fixtures/benchmark-handoff");
const archive = path.join(fixtures, "valid/archive.txt");
const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
const run = (args, env = {}) =>
  spawnSync("bash", [script, ...args], {
    encoding: "utf8",
    env: { ...process.env, CACHE_HIT: "", ARTIFACT_ID: "", BENCHMARK_SHA256: "", ...env },
  });

test("only the producer's exact archive digest is accepted", () => {
  assert.equal(run(["verify", archive], { BENCHMARK_SHA256: digest }).status, 0);
  const result = run(["verify", path.join(fixtures, "tampered/archive.txt")], {
    BENCHMARK_SHA256: digest,
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /refusing to extract or execute/);
});

test("missing archives and malformed producer digests fail closed", () => {
  assert.equal(
    run(["verify", path.join(fixtures, "missing")], { BENCHMARK_SHA256: digest }).status,
    1,
  );
  for (const BENCHMARK_SHA256 of ["", "not-a-digest", `${digest}\nother`]) {
    const result = run(["verify", archive], { BENCHMARK_SHA256 });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /invalid benchmark digest/);
  }
});

test("a cache-save warning cannot hide failure of both transports", () => {
  for (const CACHE_HIT of ["", "false"]) {
    const result = run(["available"], { CACHE_HIT });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /No exact benchmark cache or uploaded fallback/);
  }
});

test("an exact cache probe or an uploaded artifact independently suffices", () => {
  assert.equal(run(["available"], { CACHE_HIT: "true" }).status, 0);
  assert.equal(run(["available"], { CACHE_HIT: "false", ARTIFACT_ID: "123" }).status, 0);
  assert.equal(run(["available"], { CACHE_HIT: "true", ARTIFACT_ID: "123" }).status, 0);
  assert.equal(run(["available"], { ARTIFACT_ID: "invalid" }).status, 1);
});

test("unknown guard modes fail before accepting a transport", () => {
  assert.equal(run([]).status, 2);
  assert.equal(run(["other"]).status, 2);
});

test("benchmark-change-scope CLI emits full scope for --all", () => {
  const result = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "benchmark-change-scope.mts"), "--all"],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /changed=true/);
});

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

  // Cover hosted-check-metrics summarize() reading hosted-check-budgets.json
  const summaryDir = path.join(work, "summary");
  mkdirSync(summaryDir, { recursive: true });
  assert.throws(() => summarize(summaryDir), /Incomplete samples/);
  assert.ok(readFileSync(path.join(summaryDir, "summary.json"), "utf8").length > 0);

  // Cover hosted-check-build.mts dependencies build manifest hash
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
    if (cmd === "rustc") return "rustc 1.90.0 (abcd 2026-01-01)\nrelease: 1.90.0\nhost: x86_64-unknown-linux-gnu";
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

  // Cover hosted-check.mts measure() on Linux with a tiny fixture git repo
  if (process.platform === "linux") {
    const fixture = path.join(work, "fixture");
    const artifact = path.join(work, "artifact");
    const out = path.join(work, "measure-out");
    const fakeBin = path.join(work, "bin");
    mkdirSync(path.join(fixture, "node_modules/no-mistakes/node_modules/no-mistakes-linux-x64-gnu/bin"), {
      recursive: true,
    });
    mkdirSync(fakeBin, { recursive: true });
    writeFileSync(path.join(fixture, "package.json"), JSON.stringify({ name: "fixture", version: "1.0.0" }));
    writeFileSync(path.join(fixture, ".no-mistakes.yml"), "rules: []\n");
    writeFileSync(
      path.join(fixture, "node_modules/no-mistakes/package.json"),
      JSON.stringify({ name: "no-mistakes", version: "0.1.0", main: "index.js" }),
    );
    writeFileSync(path.join(fixture, "node_modules/no-mistakes/index.js"), "module.exports = {};\n");
    writeFileSync(
      path.join(fixture, "node_modules/no-mistakes/node_modules/no-mistakes-linux-x64-gnu/package.json"),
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
    assert.ok(readFileSync(path.join(out, "candidate.sample.json"), "utf8").includes('"variant": "candidate"'));
  }
});
