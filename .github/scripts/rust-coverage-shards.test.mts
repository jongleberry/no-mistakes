import assert from "node:assert/strict";
import { dirname } from "node:path";
import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  statSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { listedRunArgs } from "./rust-coverage-partition.mts";
import {
  archive,
  verify,
  shard,
  collect,
  partition,
  reportObjects,
  restoreSplitReport,
} from "./rust-coverage-shards.mts";

const fixtures = join(import.meta.dirname, "../../test-cases/rust-coverage-shards");
function hashArgs(_, build, index, total, env, bucket) {
  return ["--partition", bucket];
}

function scenario(fn) {
  const root = mkdtempSync(join(tmpdir(), "nm-coverage-shards-"));
  const bundle = join(root, "bundle");
  const input = join(root, "input");
  const env = {
    GITHUB_WORKSPACE: root,
    GITHUB_SHA: "source-revision",
    CARGO_LLVM_COV_TARGET_DIR: join(root, "coverage/target"),
    CARGO_TARGET_DIR: join(root, "coverage/target"),
  };
  const calls = [];
  const run = (args, commandEnv) => {
    calls.push({ args, env: commandEnv });
    if (args[1] === "archive")
      copyFileSync(join(fixtures, "archive.fixture"), join(bundle, "rust-tests.tar.zst"));
    else {
      const profile = commandEnv.LLVM_PROFILE_FILE.replace("%9m", "123_0");
      copyFileSync(join(fixtures, "profile.fixture"), profile);
      copyFileSync(join(fixtures, "references.fixture"), commandEnv.INSTA_SNAPSHOT_REFERENCES_FILE);
    }
    return 0;
  };
  const setup = () => {
    archive(bundle, env, run);
    mkdirSync(input);
    for (const index of [1, 2])
      shard(bundle, join(input, `rust-coverage-shard-${index}`), index, 2, env, run, hashArgs);
  };
  try {
    fn({ root, bundle, input, env, calls, run, setup });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("archive preserves every existing workspace test target and feature", () =>
  scenario(({ bundle, env, run, calls }) => {
    archive(bundle, env, run);
    assert.deepEqual(calls[0].args, [
      "nextest",
      "archive",
      "--locked",
      "--workspace",
      "--all-features",
      "--lib",
      "--bins",
      "--tests",
      "--config",
      "profile.dev.package.no-mistakes.codegen-units=64",
      "--config",
      "profile.test.package.no-mistakes.codegen-units=64",
      "--archive-file",
      join(bundle, "rust-tests.tar.zst"),
    ]);
    assert.equal(verify(bundle, env).source, env.GITHUB_SHA);
    assert.throws(() => archive(bundle, { ...env, CARGO_TARGET_DIR: "/wrong" }, run), /show-env/);
  }));

test("archive passes only the selected packages to Nextest", () =>
  scenario(({ bundle, env, run, calls }) => {
    archive(bundle, { ...env, COVERAGE_PACKAGES: '["no-mistakes-napi"]' }, run);
    assert.deepEqual(verify(bundle, env).packages, ["no-mistakes-napi"]);
    assert.deepEqual(calls[0].args, [
      "nextest",
      "archive",
      "--locked",
      "--package",
      "no-mistakes-napi",
      "--all-features",
      "--lib",
      "--bins",
      "--tests",
      "--config",
      "profile.dev.package.no-mistakes.codegen-units=64",
      "--config",
      "profile.test.package.no-mistakes.codegen-units=64",
      "--archive-file",
      join(bundle, "rust-tests.tar.zst"),
    ]);
    assert.throws(
      () => archive(bundle, { ...env, COVERAGE_PACKAGES: '["--workspace"]' }, run),
      /Cargo package/,
    );
  }));

test("combined PR shards check the selected packages once and keep hash partitions", () =>
  scenario(({ bundle, input, env, run, calls }) => {
    archive(bundle, { ...env, COVERAGE_PACKAGES: '["no-mistakes-napi"]' }, run);
    const listed = [];
    for (const index of [1, 2])
      shard(
        bundle,
        join(input, `rust-coverage-shard-${index}`),
        index,
        2,
        env,
        run,
        (_, build, i, total, commandEnv, bucket) => {
          listed.push(i);
          assert.deepEqual(build.packages, ["no-mistakes-napi"]);
          return ["--partition", bucket];
        },
      );
    assert.deepEqual(listed, [1]);
    assert.deepEqual(
      calls.slice(1).map(({ args }) => args[args.indexOf("--partition") + 1]),
      ["hash:1/2", "hash:2/2"],
    );
    collect(bundle, input, 2, env);
  }));

test("unscoped combined archives reject stale timings only on the first shard", () =>
  scenario(({ bundle, input, env, run }) => {
    archive(bundle, env, run);
    const list = () => ({
      status: 0,
      stdout: readFileSync(join(fixtures, "stale-inventory.json"), "utf8"),
    });
    const select = (archive, build, index, total, env, bucket) =>
      listedRunArgs(archive, build, index, total, env, bucket, list);
    const execute = (index) =>
      shard(bundle, join(input, `rust-coverage-shard-${index}`), index, 2, env, run, select);
    assert.throws(() => execute(1), /Update stale keys/);
    assert.equal(execute(2), 0);
  }));

test("archive integrity and embedded source/target paths are checked before execution", () =>
  scenario(({ bundle, env, run }) => {
    archive(bundle, env, run);
    for (const [key, value] of Object.entries({
      GITHUB_SHA: "other",
      GITHUB_WORKSPACE: "/other",
      CARGO_LLVM_COV_TARGET_DIR: "/other/target",
    }))
      assert.throws(() => verify(bundle, { ...env, [key]: value }), /mismatch/);
    copyFileSync(join(fixtures, "profile.fixture"), join(bundle, "rust-tests.tar.zst"));
    assert.throws(() => verify(bundle, env), /SHA-256/);
  }));

test("shards execute disjoint nextest partitions with fresh snapshot and pooled profile output", () =>
  scenario(({ setup, input, env, calls }) => {
    setup();
    for (const index of [1, 2]) {
      const call = calls[index];
      if (index === 2) {
        assert.deepEqual(call.args.slice(-10, -6), [
          "--extract-to",
          join(env.GITHUB_WORKSPACE, "coverage"),
          "--workspace-remap",
          env.GITHUB_WORKSPACE,
        ]);
      }
      assert.deepEqual(call.args.slice(-6), [
        "--partition",
        `hash:${index}/2`,
        "--no-fail-fast",
        "--retries",
        "0",
        "--ignore-default-filter",
      ]);
      assert.equal(
        call.env.CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER,
        `bash ${join(import.meta.dirname, "libtest-argv-runner.sh")}`,
      );
      assert.equal(calls[0].env.CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER, undefined);
      assert.match(call.env.LLVM_PROFILE_FILE, /no-mistakes-%9m\.profraw$/);
      assert.equal(
        call.env.INSTA_SNAPSHOT_REFERENCES_FILE,
        join(input, `rust-coverage-shard-${index}`, "references.txt"),
      );
    }
  }));

test("all shards merge without overwriting identical pool names and retain snapshot inventory", () =>
  scenario(({ setup, bundle, input, env }) => {
    setup();
    collect(bundle, input, 2, env);
    const files = readdirSync(env.CARGO_LLVM_COV_TARGET_DIR).sort();
    assert.deepEqual(files, [
      "shard-1-no-mistakes-123_0.profraw",
      "shard-2-no-mistakes-123_0.profraw",
    ]);
    for (const index of [1, 2]) {
      const staged = join(
        env.CARGO_LLVM_COV_TARGET_DIR,
        `shard-${index}-no-mistakes-123_0.profraw`,
      );
      const downloaded = join(
        input,
        `rust-coverage-shard-${index}`,
        "profiles",
        "no-mistakes-123_0.profraw",
      );
      assert.deepEqual(readFileSync(staged), readFileSync(join(fixtures, "profile.fixture")));
      assert.equal(
        statSync(staged).ino,
        statSync(downloaded).ino,
        "same-filesystem staging reuses the profile inode",
      );
    }
    assert.equal(readFileSync(join(input, "references.txt"), "utf8").trim().split(/\s+/).length, 2);
    assert.match(readFileSync(join(input, "summary.md"), "utf8"), /1\/2 \| 0 \| 1/);
    assert.throws(() => collect(bundle, input, 2, env), /already contains profile data/);
  }));

test("failed tests preserve raw profiles and exit status for diagnostic fan-in", () =>
  scenario(({ bundle, input, env, run }) => {
    archive(bundle, env, run);
    mkdirSync(input);
    for (const index of [1, 2]) {
      const status = shard(
        bundle,
        join(input, `rust-coverage-shard-${index}`),
        index,
        2,
        env,
        (args, commandEnv) => {
          assert.equal(
            JSON.parse(
              readFileSync(join(input, `rust-coverage-shard-${index}`, "result.json"), "utf8"),
            ).status,
            1,
          );
          run(args, commandEnv);
          return index === 1 ? 17 : 0;
        },
        hashArgs,
      );
      assert.equal(status, index === 1 ? 17 : 0);
    }
    assert.throws(() => collect(bundle, input, 2, env), /Shard 1 exited 17/);
    assert.equal(readdirSync(env.CARGO_LLVM_COV_TARGET_DIR).length, 2);
    assert.match(readFileSync(join(input, "summary.md"), "utf8"), /Shard 1 exited 17/);
  }));

test("spawn errors still produce a failure manifest", () =>
  scenario(({ bundle, env, run, root }) => {
    archive(bundle, env, run);
    const output = join(root, "failed-shard");
    assert.throws(
      () =>
        shard(
          bundle,
          output,
          1,
          1,
          env,
          () => {
            throw new Error("spawn failed");
          },
          hashArgs,
        ),
      /spawn failed/,
    );
    assert.equal(JSON.parse(readFileSync(join(output, "result.json"), "utf8")).status, 1);
    assert.throws(() => shard(bundle, output, 1, 1, env, run), /reuse shard output/);
  }));

test("missing, duplicate, empty and misidentified shards cannot satisfy fan-in", () => {
  for (const kind of ["missing", "empty", "identity", "non-profile"])
    scenario(({ setup, bundle, input, env }) => {
      setup();
      const folder = join(input, "rust-coverage-shard-1");
      if (kind === "missing") rmSync(folder, { recursive: true });
      if (kind === "empty") rmSync(join(folder, "profiles", "no-mistakes-123_0.profraw"));
      if (kind === "identity")
        copyFileSync(
          join(input, "rust-coverage-shard-2", "result.json"),
          join(folder, "result.json"),
        );
      if (kind === "non-profile")
        renameSync(
          join(folder, "profiles", "no-mistakes-123_0.profraw"),
          join(folder, "profiles", "other.txt"),
        );
      assert.throws(() => collect(bundle, input, 2, env), /Shard 1/);
      assert.ok(existsSync(join(input, "summary.md")));
    });
});

test("invalid shard parameters and CLI arity fail before invoking cargo", () => {
  for (const values of [
    [0, 2],
    [3, 2],
    [1, 0],
    ["1;echo", 2],
    [1, "2.5"],
  ])
    assert.throws(() => partition(...values), /shard index/);
  for (const args of [[], ["archive"], ["other"], ["collect", "one"]]) {
    const result = spawnSync(
      process.execPath,
      [join(import.meta.dirname, "rust-coverage-shards.mts"), ...args],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 1);
    assert.match(result.stderr, /Usage:/);
  }
});

test("producer discards only old profiles while reusing compiled test outputs", () =>
  scenario(({ bundle, env, run }) => {
    mkdirSync(env.CARGO_LLVM_COV_TARGET_DIR, { recursive: true });
    for (const name of ["old.profraw", "old.profdata", "binary"])
      copyFileSync(join(fixtures, "profile.fixture"), join(env.CARGO_LLVM_COV_TARGET_DIR, name));
    archive(bundle, env, run);
    assert.deepEqual(readdirSync(env.CARGO_LLVM_COV_TARGET_DIR), ["binary"]);
  }));

test("fan-in rejects profile data inherited from a stale archive or runner", () => {
  for (const name of ["unexpected.profraw", "stale.profdata"])
    scenario(({ setup, bundle, input, env }) => {
      setup();
      mkdirSync(env.CARGO_LLVM_COV_TARGET_DIR, { recursive: true });
      copyFileSync(join(fixtures, "profile.fixture"), join(env.CARGO_LLVM_COV_TARGET_DIR, name));
      assert.throws(() => collect(bundle, input, 2, env), /already contains profile data/);
      assert.deepEqual(readdirSync(env.CARGO_LLVM_COV_TARGET_DIR), [name]);
    });
});

function binaryMetadata(env) {
  const metadata = JSON.parse(
    readFileSync(join(fixtures, "binaries.json"), "utf8").replaceAll(
      "<target>",
      env.CARGO_LLVM_COV_TARGET_DIR,
    ),
  );
  for (const binary of Object.values(metadata["rust-binaries"])) {
    const file = binary["binary-path"];
    mkdirSync(dirname(file), { recursive: true });
    copyFileSync(join(fixtures, "archive.fixture"), file);
  }
  for (const binaries of Object.values(metadata["rust-build-meta"]["non-test-binaries"] || {})) {
    for (const binary of binaries) {
      const file = join(env.CARGO_LLVM_COV_TARGET_DIR, binary.path);
      mkdirSync(dirname(file), { recursive: true });
      copyFileSync(join(fixtures, "archive.fixture"), file);
    }
  }
  return metadata;
}

test("report object response file includes every archived Cargo v2 test harness without fingerprints", () =>
  scenario(({ bundle, env, run }) => {
    archive(bundle, env, run);
    const metadata = binaryMetadata(env);
    const line = reportObjects(bundle, metadata, env);
    assert.equal(line, "LLVM_COV_FLAGS=@target/llvm-cov/nextest-objects.rsp");
    const response = readFileSync(
      join(env.GITHUB_WORKSPACE, "target/llvm-cov/nextest-objects.rsp"),
      "utf8",
    );
    assert.deepEqual(
      response.trim().split("\n").map(JSON.parse),
      Object.values(metadata["rust-binaries"])
        .map((binary) => `-object=${binary["binary-path"]}`)
        .sort(),
    );
    const manifest = JSON.parse(
      readFileSync(join(env.GITHUB_WORKSPACE, "target/llvm-cov/nextest-objects.json"), "utf8"),
    );
    assert.deepEqual(
      manifest.objects,
      Object.values(metadata["rust-binaries"])
        .map((binary) => binary["binary-path"])
        .sort(),
    );
    assert.deepEqual(manifest.nonTestObjects, [
      join(env.CARGO_LLVM_COV_TARGET_DIR, "debug/no-mistakes"),
    ]);
  }));

test("report object paths retain spaces and quotes through LLVM response-file quoting", () =>
  scenario(({ bundle, env, run, root }) => {
    archive(bundle, env, run);
    const metadata = binaryMetadata(env);
    const binary = Object.values(metadata["rust-binaries"])[0];
    const quoted = join(env.CARGO_LLVM_COV_TARGET_DIR, 'unit \"quoted\" binary');
    copyFileSync(binary["binary-path"], quoted);
    binary["binary-path"] = quoted;
    const line = reportObjects(bundle, metadata, { ...env, LLVM_COV_FLAGS: "-use-color=0" });
    assert.equal(line, "LLVM_COV_FLAGS=-use-color=0 @target/llvm-cov/nextest-objects.rsp");
    const responseArgs = readFileSync(join(root, "target/llvm-cov/nextest-objects.rsp"), "utf8")
      .trim()
      .split("\n")
      .map(JSON.parse);
    assert.ok(responseArgs.includes(`-object=${quoted}`));
  }));

test("report object preparation rejects stale metadata, outside objects and conflicting LLVM flags", () =>
  scenario(({ bundle, env, run, root }) => {
    archive(bundle, env, run);
    const metadata = binaryMetadata(env);
    for (const flags of [
      "-object=other",
      "--object other",
      "-instr-profile=other",
      "@other.rsp",
      "bad\nFLAGS=value",
    ])
      assert.throws(
        () => reportObjects(bundle, metadata, { ...env, LLVM_COV_FLAGS: flags }),
        /Conflicting LLVM_COV_FLAGS/,
      );
    const stale = { ...metadata, "rust-build-meta": { "target-directory": "/other/target" } };
    assert.throws(() => reportObjects(bundle, stale, env), /metadata target differs/);
    assert.throws(
      () => reportObjects(bundle, { ...metadata, "rust-binaries": {} }, env),
      /no test binary objects/,
    );
    const binary = Object.values(metadata["rust-binaries"])[0];
    binary["binary-path"] = join(root, "outside-object");
    copyFileSync(join(fixtures, "archive.fixture"), binary["binary-path"]);
    assert.throws(() => reportObjects(bundle, metadata, env), /outside the target/);
    assert.equal(existsSync(join(root, "target/llvm-cov/nextest-objects.rsp")), false);
    const badNonTest = binaryMetadata(env);
    const nonTestList = Object.values(badNonTest["rust-build-meta"]["non-test-binaries"])[0];
    nonTestList[0].path = "../outside-non-test";
    copyFileSync(join(fixtures, "archive.fixture"), join(root, "coverage/outside-non-test"));
    assert.throws(() => reportObjects(bundle, badNonTest, env), /outside the target/);
  }));

test("split PR archives validate both groups and retain distinct profile identities", () =>
  scenario(({ bundle, input, env }) => {
    const splitEnv = { ...env, COVERAGE_SPLIT: "true", INTEGRATION_SHARDS: "2" };
    const buildCalls = [];
    for (const group of ["lib", "integration"]) {
      const folder = join(bundle, `rust-coverage-build-${group}`);
      const groupEnv = { ...splitEnv, COVERAGE_GROUP: group };
      archive(folder, groupEnv, (args) => {
        buildCalls.push(args.slice(5, args.indexOf("--archive-file")));
        copyFileSync(join(fixtures, "archive.fixture"), join(folder, "rust-tests.tar.zst"));
        return 0;
      });
      assert.throws(() => verify(folder, env), /group mismatch/);
      const count = group === "integration" ? 2 : 1;
      for (let i = 1; i <= count; i++)
        shard(
          folder,
          join(input, `rust-coverage-shard-${group}-${i}`),
          i,
          count,
          groupEnv,
          (args, runnerEnv) => {
            assert.deepEqual(args.slice(2, 4), ["--filterset", "all()"]);
            assert.ok(!args.includes("--partition"));
            copyFileSync(join(fixtures, "profile.fixture"), runnerEnv.LLVM_PROFILE_FILE);
            copyFileSync(
              join(fixtures, "references.fixture"),
              runnerEnv.INSTA_SNAPSHOT_REFERENCES_FILE,
            );
            return 0;
          },
          (_, build, index, total) => {
            assert.equal(build.group, group);
            assert.equal(index, i);
            assert.equal(total, count);
            return ["--filterset", "all()"];
          },
        );
    }
    const codegenArgs = [
      "--config",
      "profile.dev.package.no-mistakes.codegen-units=64",
      "--config",
      "profile.test.package.no-mistakes.codegen-units=64",
    ];
    assert.deepEqual(buildCalls, [
      ["--lib", ...codegenArgs],
      ["--bins", "--test", "*", ...codegenArgs],
    ]);
    collect(bundle, input, 1, splitEnv);
    assert.deepEqual(readdirSync(env.CARGO_LLVM_COV_TARGET_DIR).sort(), [
      "shard-integration-1-no-mistakes-%9m.profraw",
      "shard-integration-2-no-mistakes-%9m.profraw",
      "shard-lib-1-no-mistakes-%9m.profraw",
    ]);
    const references = readFileSync(join(fixtures, "references.fixture"), "utf8");
    assert.equal(
      readFileSync(join(input, "references.txt"), "utf8"),
      `${references}\n${references}\n${references}`,
    );
  }));

test("filtered split coverage shards skip empty shards cleanly and emit filtered-packages.json", () =>
  scenario(({ bundle, input, env }) => {
    const splitEnv = {
      ...env,
      COVERAGE_SPLIT: "true",
      INTEGRATION_SHARDS: "1",
      CARGO_TEST_PLAN_FILTER: "!package(=no-mistakes)",
    };
    for (const group of ["lib", "integration"]) {
      const folder = join(bundle, `rust-coverage-build-${group}`);
      const groupEnv = { ...splitEnv, COVERAGE_GROUP: group };
      archive(folder, groupEnv, (args) => {
        copyFileSync(join(fixtures, "archive.fixture"), args[args.indexOf("--archive-file") + 1]);
        return 0;
      });
      const outDir = join(input, `rust-coverage-shard-${group}-1`);
      const status = shard(
        folder,
        outDir,
        1,
        1,
        groupEnv,
        (args, runnerEnv) => {
          assert.equal(group, "lib");
          copyFileSync(join(fixtures, "profile.fixture"), runnerEnv.LLVM_PROFILE_FILE);
          copyFileSync(
            join(fixtures, "references.fixture"),
            runnerEnv.INSTA_SNAPSHOT_REFERENCES_FILE,
          );
          return 0;
        },
        () => (group === "integration" ? null : ["--filterset", "all()"]),
      );
      assert.equal(status, 0);
      const manifest = JSON.parse(readFileSync(join(outDir, "result.json"), "utf8"));
      assert.deepEqual(manifest.filteredPackages, ["no-mistakes"]);
      assert.equal(Boolean(manifest.empty), group === "integration");
    }
    rmSync(join(input, "rust-coverage-shard-integration-1", "profiles"), {
      recursive: true,
      force: true,
    });
    collect(bundle, input, 1, splitEnv);
    assert.deepEqual(JSON.parse(readFileSync(join(input, "filtered-packages.json"), "utf8")), [
      "no-mistakes",
    ]);
    rmSync(env.CARGO_LLVM_COV_TARGET_DIR, { recursive: true, force: true });
    rmSync(join(input, "rust-coverage-shard-lib-1", "profiles"), {
      recursive: true,
      force: true,
    });
    assert.throws(() => collect(bundle, input, 1, splitEnv), /Shard lib-1:/);
  }));

test("split restore checks both staged archives before publishing files", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "nm-split-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const target = join(root, "coverage/target");
  const env = {
    GITHUB_WORKSPACE: root,
    GITHUB_SHA: "revision",
    COVERAGE_SPLIT: "true",
    CARGO_TARGET_DIR: target,
    CARGO_LLVM_COV_TARGET_DIR: target,
  };
  for (const group of ["lib", "integration"]) {
    const bundle = join(root, "rust-coverage-build-" + group);
    archive(bundle, { ...env, COVERAGE_GROUP: group }, () => {
      copyFileSync(join(fixtures, "archive.fixture"), join(bundle, "rust-tests.tar.zst"));
      return 0;
    });
  }
  const attempt = (mode) => {
    const stages = new Set();
    return restoreSplitReport(root, env, async (command, args) => {
      assert.equal(command, "cargo");
      assert.deepEqual(args.slice(0, 3), ["nextest", "list", "--archive-file"]);
      const stage = args[args.indexOf("--extract-to") + 1];
      const group = stage.endsWith("lib") ? "lib" : "integration";
      stages.add(stage);
      assert.ok(statSync(stage).isDirectory());
      await Promise.resolve();
      assert.equal(stages.size, 2);
      if (mode === "failure" && group === "lib") throw new Error("extract failed");
      const dir = join(stage, "target");
      const metadata = binaryMetadata({ CARGO_LLVM_COV_TARGET_DIR: dir });
      const binaries = Object.entries(metadata["rust-binaries"]);
      const [id, binary] = binaries[group === "lib" || mode === "duplicate" ? 0 : 1];
      binary["binary-path"] = binary["binary-path"].replace(dir, target);
      metadata["rust-binaries"] = { [id]: binary };
      metadata["rust-build-meta"]["target-directory"] = target;
      mkdirSync(join(dir, "nextest"));
      const file = join(fixtures, group === "lib" ? "archive.fixture" : "profile.fixture");
      copyFileSync(file, join(dir, "nextest/binaries-metadata.json"));
      if (mode === "collision") copyFileSync(file, join(dir, "debug/no-mistakes"));
      return { stdout: JSON.stringify(metadata) };
    });
  };
  await assert.rejects(attempt("failure"), /extract failed/);
  await assert.rejects(attempt("duplicate"), /duplicate test binary/);
  await assert.rejects(attempt("collision"), /Conflicting coverage archive entry/);
  assert.deepEqual(readdirSync(dirname(target)), []);
  assert.equal(await attempt("success"), "LLVM_COV_FLAGS=@target/llvm-cov/nextest-objects.rsp");
  assert.deepEqual(
    readFileSync(join(target, "nextest/binaries-metadata.json")),
    readFileSync(join(fixtures, "profile.fixture")),
  );
});
