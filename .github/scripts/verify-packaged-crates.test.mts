import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  buildSyntheticWorkspaceManifest,
  findPackagedArchives,
  publishablePackages,
  verifyPackagedCrates,
} from "./verify-packaged-crates.mts";

type TestRunner = NonNullable<Parameters<typeof verifyPackagedCrates>[0]>["runner"];
type Stub = { status: number | null; stdout?: string; stderr?: string; error?: Error };

function withTempDir(prefix: string, fn: (dir: string) => void) {
  const dir = mkdtempSync(path.join(os.tmpdir(), prefix));
  try {
    fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function createFakeCrate(outDir: string, dirName: string, manifestBody: string) {
  withTempDir("fake-crate-stage-", (staging) => {
    mkdirSync(path.join(staging, dirName), { recursive: true });
    writeFileSync(path.join(staging, dirName, "Cargo.toml"), manifestBody);
    mkdirSync(outDir, { recursive: true });
    execFileSync("tar", ["-czf", path.join(outDir, `${dirName}.crate`), "-C", staging, dirName]);
  });
}

const pkg = (name: string, version = "0.1.0") => ({
  name,
  version,
  archiveName: `${name}-${version}.crate`,
  dirName: `${name}-${version}`,
});

test("publishablePackages, findPackagedArchives, and buildSyntheticWorkspaceManifest", () => {
  const packages = publishablePackages({
    workspace_members: ["ws/b", "ws/a", "ws/private", "ws/custom"],
    packages: [
      { id: "ws/b", name: "crate-b", version: "0.2.0", publish: null },
      { id: "ws/a", name: "crate-a", version: "0.2.0", publish: null },
      { id: "ws/private", name: "crate-private", version: "0.2.0", publish: [] },
      { id: "ws/custom", name: "crate-custom", version: "0.2.0", publish: ["crates-io"] },
      { id: "ext/c", name: "external-dep", version: "1.0.0", publish: null },
    ],
  });
  assert.deepEqual(packages, [
    pkg("crate-a", "0.2.0"),
    pkg("crate-b", "0.2.0"),
    pkg("crate-custom", "0.2.0"),
  ]);

  withTempDir("find-archives-test-", (dir) => {
    const [pkgA, pkgB] = [pkg("crate-a", "1.0.0"), pkg("crate-b", "1.0.0")];
    mkdirSync(path.join(dir, "tmp-crate"), { recursive: true });
    writeFileSync(path.join(dir, "tmp-crate", pkgA.archiveName), "");
    writeFileSync(path.join(dir, pkgB.archiveName), "");
    assert.deepEqual(
      findPackagedArchives(dir, [pkgA, pkgB]).map((entry) => entry.archivePath),
      [path.join(dir, "tmp-crate", pkgA.archiveName), path.join(dir, pkgB.archiveName)],
    );
    assert.throws(
      () => findPackagedArchives(dir, [pkgA, pkg("crate-missing", "1.0.0")]),
      /Missing packaged crate archive\(s\).*crate-missing-1\.0\.0\.crate/,
    );
  });

  assert.equal(
    buildSyntheticWorkspaceManifest([pkg("alpha"), pkg("beta")]),
    '[workspace]\nmembers = [\n  "alpha-0.1.0",\n  "beta-0.1.0",\n]\nresolver = "2"\n\n[patch.crates-io]\nalpha = { path = "alpha-0.1.0" }\nbeta = { path = "beta-0.1.0" }\n',
  );
});

test("verifyPackagedCrates packages, unpacks, synthesizes workspace, checks once, and cleans up", () => {
  withTempDir("verify-pkg-", (base) => {
    const [repoRoot, runnerTemp] = [path.join(base, "repo"), path.join(base, "tmp")];
    mkdirSync(path.join(repoRoot, ".cargo"), { recursive: true });
    mkdirSync(runnerTemp, { recursive: true });
    writeFileSync(path.join(repoRoot, "Cargo.lock"), "# lockfile\n");
    writeFileSync(path.join(repoRoot, ".cargo", "config.toml"), "[build]\n");
    const staleDir = path.join(repoRoot, "target", "package", "tmp-crate");
    mkdirSync(staleDir, { recursive: true });
    writeFileSync(path.join(staleDir, "stale-0.0.1.crate"), "stale");
    const buildDir = path.join(repoRoot, "target", "debug", "build");
    mkdirSync(path.join(buildDir, "alpha"), { recursive: true });
    mkdirSync(path.join(buildDir, "serde-1234"), { recursive: true });
    const metadata = JSON.stringify({
      workspace_members: ["m/a", "m/b", "m/priv"],
      packages: [
        { id: "m/a", name: "alpha", version: "0.1.0", publish: null },
        { id: "m/b", name: "beta", version: "0.1.0", publish: null },
        { id: "m/priv", name: "priv", version: "0.1.0", publish: [] },
      ],
    });
    const calls: string[] = [];
    let checkOpts: { dir: string; target?: string; debug?: string; args: string[] } | undefined;
    let observed = { manifest: "", lock: "", config: "" };
    const status = verifyPackagedCrates({
      repoRoot,
      env: { RUNNER_TEMP: runnerTemp, CARGO_TARGET_DIR: undefined },
      runner(command, args, opts) {
        calls.push(`${command} ${args[0]}`);
        if (args[0] === "metadata") return { status: 0, stdout: metadata };
        if (args[0] === "publish") {
          assert.equal(existsSync(path.join(staleDir, "stale-0.0.1.crate")), false);
          createFakeCrate(staleDir, "alpha-0.1.0", '[package]\nname = "alpha"\n');
          createFakeCrate(staleDir, "beta-0.1.0", '[package]\nname = "beta"\n');
          return { status: 0 };
        }
        if (args[0] === "fetch") return { status: 0 };
        if (command === "tar") {
          return spawnSync(command, args, { cwd: opts.cwd, env: opts.env, stdio: "pipe" });
        }
        checkOpts = {
          dir: opts.cwd,
          target: opts.env.CARGO_TARGET_DIR,
          debug: opts.env.CARGO_PROFILE_DEV_DEBUG,
          args,
        };
        observed = {
          manifest: readFileSync(path.join(opts.cwd, "Cargo.toml"), "utf8"),
          lock: readFileSync(path.join(opts.cwd, "Cargo.lock"), "utf8"),
          config: readFileSync(path.join(opts.cwd, ".cargo", "config.toml"), "utf8"),
        };
        assert.equal(existsSync(path.join(opts.cwd, "alpha-0.1.0", "Cargo.toml")), true);
        assert.equal(existsSync(path.join(buildDir, "alpha")), false);
        assert.equal(existsSync(path.join(buildDir, "serde-1234")), true);
        return { status: 0 };
      },
    });
    assert.equal(status, 0);
    assert.ok(checkOpts?.dir.startsWith(path.join(runnerTemp, "package-verify-")));
    assert.equal(existsSync(checkOpts!.dir), false);
    assert.deepEqual([observed.lock, observed.config], ["# lockfile\n", "[build]\n"]);
    assert.match(observed.manifest, /beta = \{ path = "beta-0\.1\.0" \}/);
    assert.equal(
      calls.join(","),
      "cargo metadata,cargo publish,cargo fetch,tar -xzf,tar -xzf,cargo check",
    );
    assert.deepEqual([checkOpts?.target, checkOpts?.debug], [path.join(repoRoot, "target"), "0"]);
    assert.deepEqual(checkOpts?.args, ["check", "--offline", "--workspace", "--lib", "--bins"]);
  });
});

test("verifyPackagedCrates forwards stderr, propagates errors, and cleans up", () => {
  withTempDir("verify-pkg-err-", (base) => {
    const [repoRoot, runnerTemp] = [path.join(base, "repo"), path.join(base, "tmp")];
    for (const dir of [repoRoot, runnerTemp]) mkdirSync(dir, { recursive: true });
    const meta =
      '{"workspace_members":["m/a"],"packages":[{"id":"m/a","name":"alpha","version":"0.1.0","publish":null}]}';
    const tmpCrateDir = path.join(repoRoot, "target", "package", "tmp-crate");
    writeFileSync(path.join(repoRoot, "Cargo.lock"), "# lockfile\n");
    let capturedStderr = "";
    const stderr = { write: (chunk: string) => (capturedStderr += chunk) };
    const run = (runner: TestRunner, extraEnv = {}) =>
      verifyPackagedCrates({
        repoRoot,
        env: { RUNNER_TEMP: runnerTemp, ...extraEnv },
        runner,
        stderr,
      });
    const bySub =
      (map: Record<string, Stub>): TestRunner =>
      (_cmd, args) =>
        map[args[0]] ?? { status: 0 };

    assert.equal(
      run(bySub({ metadata: { status: 101, stderr: "error: lockfile out of date\n" } }), {
        CARGO_TARGET_DIR: "custom",
      }),
      101,
    );
    assert.equal(capturedStderr, "error: lockfile out of date\n");
    assert.throws(
      () =>
        run(bySub({ metadata: { status: 0, stdout: '{"workspace_members":[],"packages":[]}' } })),
      /No publishable/,
    );
    assert.equal(run(bySub({ metadata: { status: 0, stdout: meta }, publish: { status: 2 } })), 2);
    assert.equal(run(bySub({ metadata: { status: 0, stdout: meta }, fetch: { status: 3 } })), 3);
    assert.throws(
      () => run(bySub({ metadata: { status: null, error: new Error("spawn failed") } })),
      /spawn failed/,
    );

    for (const [tarStatus, expected] of [
      [1, /Failed to unpack/],
      [0, /is missing alpha-0\.1\.0\/Cargo\.toml/],
    ] as const) {
      let tempDir = "";
      const tarRunner: TestRunner = (cmd, args, opts) => {
        if (args[0] === "metadata") return { status: 0, stdout: meta };
        if (args[0] === "publish") {
          createFakeCrate(tmpCrateDir, "alpha-0.1.0", '[package]\nname = "alpha"\n');
        } else if (cmd === "tar") {
          tempDir = opts.cwd;
          return { status: tarStatus };
        }
        return { status: 0 };
      };
      assert.throws(() => run(tarRunner, { CARGO_TARGET_DIR: undefined }), expected);
      assert.equal(existsSync(tempDir), false);
    }
  });
});
