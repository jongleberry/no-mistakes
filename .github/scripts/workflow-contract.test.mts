import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";

for (const workflow of ["ci", "benchmarks", "rust-backstop"]) {
  test(`${workflow} uses the shared Rust download retry`, () => {
    const file = new URL(`../workflows/${workflow}.yml`, import.meta.url);
    const { jobs } = readWorkflow(file);
    let installs = 0;
    for (const job of Object.values<{ steps?: { uses?: string; with?: { toolchain?: string } }[] }>(
      jobs,
    )) {
      for (const step of job.steps ?? []) {
        assert.ok(!step.uses?.startsWith("dtolnay/rust-toolchain@"));
        if (step.with?.toolchain !== "stable") continue;
        assert.equal(step.uses, "./.github/actions/install-rust");
        installs++;
      }
    }
    assert.ok(installs > 0);
  });
}

for (const [failure, attempts] of [
  ["could not download file: tcp connect error: Connection timed out (os error 110)", 5],
  [
    "checksum failed for x: this is likely due to an ongoing update of the official release server",
    5,
  ],
  ["checksum failed for x", 1],
  ["could not download file: status code: 404", 1],
  ["component unavailable", 1],
  ["could not download file: actively refused it (os error 10061)", 5],
  ["could not download file: status code: 429", 5],
  ["no release found for 'stable'", 1],
] as const) {
  test(`rustup attempts ${attempts} times for ${failure}`, () => {
    const run = spawnSync(
      "bash",
      [
        "-c",
        `
      rustup() { echo "$FAILURE" >&2; return 17; }
      sleep() { :; }
      source .github/actions/install-rust/install.sh
    `,
      ],
      {
        cwd: new URL("../../", import.meta.url),
        env: { ...process.env, FAILURE: failure, CHANNEL: "stable", COMPONENTS: "" },
        encoding: "utf8",
      },
    );
    assert.equal(run.status, 17, run.stderr);
    assert.equal(run.stderr.split(failure).length - 1, attempts);
  });
}

test("a recovered install forwards components and preserves the cache key", () => {
  const run = spawnSync(
    "bash",
    [
      "-c",
      `
    rustup() {
      echo "$*" >&2
      if [[ $1 == toolchain && $retried == no ]]; then
        echo "could not download file: Connection reset" >&2
        return 1
      fi
    }
    sleep() { retried=yes; }
    rustc() { printf 'commit-date: 2026-01-02\\ncommit-hash: abcdef\\n'; }
    set -o pipefail
    source .github/actions/install-rust/install.sh | cat
  `,
    ],
    {
      cwd: new URL("../../", import.meta.url),
      env: {
        ...process.env,
        retried: "no",
        CARGO_HOME: "",
        RUNNER_OS: "Windows",
        USERPROFILE: "C:\\Users\\runner",
        CHANNEL: "stable",
        COMPONENTS: "clippy, rustfmt",
        GITHUB_OUTPUT: "/dev/stdout",
        GITHUB_ENV: "/dev/stdout",
      },
      encoding: "utf8",
    },
  );
  assert.equal(run.status, 0, run.stderr);
  assert.equal((run.stdout + run.stderr).split("--component clippy,rustfmt").length - 1, 2);
  assert.ok(run.stdout.includes("CARGO_HOME=C:\\Users\\runner\\.cargo"));
  assert.match(run.stdout, /cachekey=20260102abcd/);
});
