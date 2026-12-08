// ci-tag: windows-native
import { workflowJob } from "./workflow-contract.mts";
import assert from "node:assert/strict";
import { platformFiles } from "./native-api-files.mts";
import * as reporter from "./report-native-job-timing.mts";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { commands, buildInvocation } from "./native-rust-tests.mts";
const root = path.resolve(import.meta.dirname, "../..");
const saved = path.join(root, "test-cases/native-rust-tests");
import expected from "../../test-cases/native-rust-tests/expected.json" with { type: "json" };
import profile from "../../test-cases/native-build-diagnostics/reports/macos-profile.json" with { type: "json" };

for (const platform of ["Windows", "macOS"]) {
  const overrides = platform === "macOS" ? profile : [];
  const base = ["test", "--locked", "-p", "no-mistakes-invocation"];
  test(`native ${platform} builds the invocation tests independently of the runtime`, () => {
    const env = { RUNNER_OS: platform };
    assert.deepEqual(buildInvocation(["node", "wrapper"], env).args, [
      "build",
      ...overrides,
      "--locked",
      "-p",
      "no-mistakes",
      "-p",
      "no-mistakes-napi",
      "--timings",
      "--verbose",
      "--message-format=json-render-diagnostics",
    ]);
    for (const mode of ["build", "archive-build", "run"]) {
      for (const args of commands(mode, platform)) {
        assert.deepEqual(args.slice(0, base.length), base);
        assert.ok(!args.some((arg) => /opt-level|debug|assertions|features/.test(arg)));
      }
    }
  });
  test(
    `native ${platform} precompilation and execution retain every selected target and case`,
    { skip: process.platform === "win32" },
    () => {
      const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-rust-tests-"));
      fs.cpSync(path.join(saved, "fixture"), directory, { recursive: true });
      fs.chmodSync(path.join(directory, "bin/cargo"), 0o755);
      const env = {
        ...process.env,
        RUNNER_OS: platform,
        RUSTFLAGS: "-D warnings",
        CARGO_TARGET_DIR: path.join(directory, "target"),
        PATH: `${path.join(directory, "bin")}${path.delimiter}${process.env.PATH}`,
      };
      delete env.NO_MISTAKES_BUILD_NAPI;
      const options = { cwd: directory, env, encoding: "utf8", timeout: 20000 };
      try {
        const compiled = spawnSync(
          process.execPath,
          [path.join(import.meta.dirname, "native-rust-tests.mts"), "build"],
          options,
        );
        assert.equal(compiled.status, 0, compiled.stderr);
        const metadata = JSON.parse(
          fs.readFileSync(
            path.join(directory, "target/native-test-build-diagnostics/0/metadata.json"),
            "utf8",
          ),
        );
        assert.deepEqual(metadata.command, ["cargo", ...commands("build", platform)[0]]);
        const result = spawnSync(
          process.execPath,
          [path.join(import.meta.dirname, "native-rust-tests.mts"), "run"],
          options,
        );
        assert.equal(result.status, 0, result.stderr);
        const compiledCount = commands("build", platform).length;
        const captured = fs
          .readFileSync(path.join(directory, "commands.jsonl"), "utf8")
          .trim()
          .split("\n")
          .map(JSON.parse);
        assert.deepEqual(
          captured.slice(compiledCount).map(({ args }) => args),
          expected[platform].map((args) => [...base, ...args]),
        );
        const selectors = [
          ...new Map(
            expected[platform].map((args) => [args.slice(0, 2).join(" "), args.slice(0, 2)]),
          ).values(),
        ].flat();
        assert.deepEqual(
          captured.slice(0, compiledCount).map(({ args }) => args),
          Array.from({ length: selectors.length / 2 }, (_, index) => {
            const sel = selectors.slice(index * 2, index * 2 + 2);
            return [...base, "--no-run", "--timings", "--verbose", ...sel];
          }),
        );
        assert.ok(
          captured.every(
            ({ napi, rustflags, target }) =>
              napi == null && rustflags === env.RUSTFLAGS && target === env.CARGO_TARGET_DIR,
          ),
        );
        const failed = spawnSync(
          process.execPath,
          [path.join(import.meta.dirname, "native-rust-tests.mts"), "run"],
          { ...options, env: { ...env, NATIVE_TEST_FIXTURE_EXIT: "17" } },
        );
        assert.equal(failed.status, 17);
        assert.equal(
          fs.readFileSync(path.join(directory, "commands.jsonl"), "utf8").trim().split("\n").length,
          captured.length + 1,
        );
        const failedBuild = spawnSync(
          process.execPath,
          [path.join(import.meta.dirname, "native-rust-tests.mts"), "build"],
          { ...options, env: { ...env, NATIVE_TEST_FIXTURE_EXIT: "17" } },
        );
        assert.equal(failedBuild.status, 17);
        assert.equal(
          fs.readFileSync(path.join(directory, "commands.jsonl"), "utf8").trim().split("\n").length,
          captured.length + 2,
        );
      } finally {
        fs.rmSync(directory, { recursive: true, force: true });
      }
    },
  );
}

test("native workflow keeps independent runtime and Rust archive builds", () => {
  const workflow = fs.readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8");
  const job = (name) => workflowJob(workflow, name);
  const runtime = job("native-api-tests");
  const archive = job("native-test-build");
  assert.match(runtime, /node \.github\/scripts\/build-native.mts/);
  assert.doesNotMatch(runtime, /crate-type = \["rlib", "cdylib"\]/);
  assert.match(runtime, /name: native-runtime-\$\{\{ matrix.target \}\}/);
  assert.match(archive, /node \.github\/scripts\/native-test-archive.mts build/);
  assert.doesNotMatch(archive, /crate-type = \["rlib", "cdylib"\]/);
  for (const producer of [runtime]) {
    assert.doesNotMatch(producer, /NO_MISTAKES_BUILD_NAPI/);
    assert.match(producer, /uses: actions\/cache\/restore@/);
    assert.match(producer, /shared-key: cargo-registry-v1/);
    assert.match(producer, /cache-targets: false/);
    assert.doesNotMatch(
      producer,
      /hashFiles\([^)]*\.github\/workflows|github.sha.*cache|native-test-artifacts-v1/,
    );
  }
  assert.doesNotMatch(archive, /NO_MISTAKES_BUILD_NAPI|actions\/cache\/restore@/);
  assert.match(archive, /shared-key: native-rust-tests-v1-x86_64-pc-windows-msvc/);
  const rust = job("native-rust-tests");
  const api = job("native-api-tests");
  assert.match(rust, /needs: \[changes, native-test-build\]/);
  assert.match(
    rust,
    /native-test-archive.mts run \$\{\{ matrix.shard \}\} \$\{\{ matrix.total \}\}/,
  );
  assert.match(api, /needs: changes/);
  assert.match(api, /native-api-shards.mts \$\{\{ matrix.shard \}\} \$\{\{ matrix.total \}\}/);
  for (const [consumer, windowsCount] of [
    [`${rust}\n${job("native-rust-tests-macos")}`, 1],
    [`${api}\n${job("native-api-tests-macos")}`, 1],
  ]) {
    const rows = [
      ...consumer.matchAll(/- os:\s+(\S+)\s+target:\s+(\S+)\s+shard:\s+(\d+)\s+total:\s+(\d+)/g),
    ];
    assert.equal(rows.length, windowsCount + 1);
    for (const [os, target, count] of [
      ["windows-2025", "x86_64-pc-windows-msvc", windowsCount],
      ["macos-15", "aarch64-apple-darwin", 1],
    ]) {
      const selected = rows.filter((row) => row[1] === os);
      assert.deepEqual(
        selected.map((row) => Number(row[3])),
        Array.from({ length: count }, (_, index) => index + 1),
      );
      assert.ok(selected.every((row) => row[2] === target && Number(row[4]) === count));
    }
    assert.match(consumer, /matrix.shard \}\}\/\$\{\{ matrix.total/);
  }
  assert.deepEqual(platformFiles, ["packages/no-mistakes/scripts/real-napi-api.test.js"]);
  assert.match(rust, /actions\/download-artifact@[a-f0-9]{40}/);
  assert.match(api, /python .github\/scripts\/download-native-runtime.py/);
  assert.doesNotMatch(
    rust,
    /cargo (build|test)|native-test-archive.mts build|build-native.mts/,
  );
});

test("native job timing reports the split compile phases and rejects incomplete baselines", () => {
  const step = (name, start, end, conclusion = "success") => ({
    name,
    started_at: `2026-11-12T00:${start}:00Z`,
    completed_at: `2026-11-12T00:${end}:00Z`,
    conclusion,
  });
  const beforeJob = {
    started_at: "2026-11-12T00:00:00Z",
    steps: [
      step("Build native CLI and N-API addon", "00", "10"),
      step("Run platform-specific Rust tests", "10", "20"),
      step("Run native CLI smoke test", "20", "21"),
      step("Run real N-API API test", "21", "22"),
    ],
  };
  const afterJob = {
    started_at: "2026-11-12T00:00:00Z",
    steps: [
      step("Build native CLI and N-API addon", "00", "10"),
      step("Precompile native Rust test targets", "10", "25"),
      step("Run platform-specific Rust tests", "25", "30"),
      step("Run native CLI smoke test", "30", "31"),
      step("Run real N-API API test", "31", "32"),
    ],
  };
  assert.equal(reporter.compileWorkloadFailed(beforeJob), true);
  assert.equal(reporter.compileWorkloadFailed(afterJob), false);
  const markdown = reporter.buildMarkdown({
    jobName: "Native tests (macOS ARM64)",
    afterJob,
    beforeJob,
    afterSha: "after",
    beforeSha: "before",
  });
  assert.match(markdown, /\| Precompile native Rust test targets \| n\/a \| 15m 0s \|/);
  assert.match(markdown, /base run incomplete/);
});

test("commands rejects unknown modes with usage", () => {
  assert.throws(() => commands("unknown", "Windows"), /usage: native-rust-tests\.mts/);
});

test("report-native-job-timing main writes markdown and appends step summary", async () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "native-job-timing-main-"));
  const summaryPath = path.join(work, "summary.md");
  try {
    await assert.rejects(() => reporter.main({}), /missing GITHUB_REPOSITORY/);
    const job = {
      name: "Native Rust tests (windows-2025, 1/1)",
      conclusion: "success",
      started_at: "2026-12-01T00:00:00Z",
      completed_at: "2026-12-01T00:05:00Z",
      steps: [],
    };
    let written = "";
    await reporter.main(
      {
        GITHUB_REPOSITORY: "jongleberry/no-mistakes",
        GITHUB_RUN_ID: "123",
        JOB_NAME: job.name,
        BASE_SHA: "aaaaaaa",
        BASE_REF: "main",
        HEAD_SHA: "bbbbbbb",
        GITHUB_STEP_SUMMARY: summaryPath,
      },
      {
        loadJobs: async () => [job],
        findBeforeJob: async () => ({ job, sha: "aaaaaaa" }),
        write: (text) => {
          written += text;
        },
      },
    );
    assert.match(written, /Native Rust tests/);
    assert.equal(fs.readFileSync(summaryPath, "utf8"), `${written}\n`);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

