import assert from "node:assert/strict";
import path from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import { bunTestCiViolations, readWorkflow } from "./workflow-contract.mts";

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

const root = path.resolve(import.meta.dirname, "../..");
const suites = ["rust-backstop", "rust-main", "javascript-main", "browser-main", "quality-main"];
const workflows = new Map(
  suites.map((name) => [name, readWorkflow(path.join(root, ".github/workflows", name + ".yml"))]),
);

test("the Bun test:ci contract fixture detects missing, late, and wrong-version installs", () => {
  const fixture = readWorkflow(
    path.join(import.meta.dirname, "fixtures/workflow-contract/bun-test-ci.yml"),
  );
  assert.deepEqual(bunTestCiViolations(fixture), [
    "missing-bun step 1: missing-bun-1.5.0",
    "late-bun step 1: bun-installed-after-test",
    "wrong-bun-version step 2: missing-bun-1.5.0",
  ]);
});

test("main checkouts leave time for Git to abort and checkout to retry", () => {
  const dir = path.join(root, ".github/workflows");
  for (const file of readdirSync(dir).filter((name) => name.endsWith(".yml"))) {
    const workflow = readWorkflow(path.join(dir, file));
    const triggers = workflow.on;
    if (
      ![triggers.push, triggers.workflow_run].some((event) => event?.branches?.includes("main"))
    ) {
      continue;
    }
    type Step = {
      uses?: string;
      env?: object;
      with?: { repository?: string };
      "timeout-minutes"?: number;
    };
    for (const [id, job] of Object.entries<{ steps?: Step[]; env?: object }>(workflow.jobs)) {
      for (const step of job.steps ?? []) {
        if (!step.uses?.startsWith("actions/checkout@")) continue;
        const env = { ...workflow.env, ...job.env, ...step.env };
        const location = `${file} job ${id}`;
        // A 46.55 MB pack takes 274s at 170 KB/s. Keep shorter and external checkouts unchanged.
        const fullBudget = step["timeout-minutes"] === 5 && !step.with?.repository;
        assert.equal(env.GIT_HTTP_LOW_SPEED_LIMIT, fullBudget ? "170000" : "300000", location);
        assert.equal(env.GIT_HTTP_LOW_SPEED_TIME, fullBudget ? "60" : "20", location);
        // Budget 3 × 60s plus two 20s waits for five-minute steps, 3 × 20s plus waits otherwise.
        assert.ok((step["timeout-minutes"] ?? 0) >= 2, location);
      }
    }
  }
});

test("every workflow job that runs test:ci installs Bun 1.5.0 first", () => {
  const workflowDir = path.join(root, ".github/workflows");
  const violations = readdirSync(workflowDir)
    .filter((file) => file.endsWith(".yml"))
    .flatMap((file) =>
      bunTestCiViolations(readWorkflow(path.join(workflowDir, file))).map(
        (violation) => `${file}: ${violation}`,
      ),
    );
  assert.deepEqual(violations, []);
});

// Actions wildcards include dotfiles. Node's globber skips leading dots, so
// encode dots in both operands with a character Git paths cannot contain.
const encodeDots = (value: string) => value.replaceAll(".", "\0");
const filters = new Map(
  suites.map((name) => [name, workflows.get(name).on.push.paths.map(encodeDots)]),
);

function matches(name: string, file: string) {
  const encoded = encodeDots(file);
  return filters.get(name).some((pattern: string) => path.posix.matchesGlob(encoded, pattern));
}

function triggered(file: string) {
  return suites.filter((name) => matches(name, file));
}

test("each main suite has independent concurrency and includes its build and CI inputs", () => {
  for (const [name, workflow] of workflows) {
    assert.deepEqual(workflow.on.push.branches, ["main"], name);
    assert.equal(workflow.concurrency["cancel-in-progress"], false, name);
    // The backstop has a separate contract for its manual dispatch group.
    if (name !== "rust-backstop") {
      assert.equal(workflow.concurrency.group, name + "-${{ github.ref }}");
    }
    const patterns = workflow.on.push.paths;
    assert.ok(
      patterns.every((pattern: string) => !pattern.startsWith("!")),
      name,
    );
    for (const input of [
      ".github/**",
      ".cargo/**",
      "Cargo.lock",
      "Cargo.toml",
      "rust-toolchain.toml",
      "package.json",
      "pnpm-lock.yaml",
      "pnpm-workspace.yaml",
    ]) {
      assert.ok(patterns.includes(input), `${name} must include ${input}`);
    }
  }
});

test("main suite filters select whole suites for representative single-file pushes", () => {
  const examples = [
    [
      "crates/no-mistakes-postgres-sql/src/lib.rs",
      ["rust-backstop", "rust-main", "javascript-main", "quality-main"],
    ],
    [
      "packages/eslint-plugin-no-mistakes/src/component-functions.js",
      ["javascript-main", "quality-main"],
    ],
    [
      "docs/development/ci-builds.md",
      ["rust-backstop", "rust-main", "javascript-main", "quality-main"],
    ],
    ...[".jscpd.json", ".lycheeignore", ".oxlintrc.json"].map(
      (file) => [file, ["javascript-main", "quality-main"]] as const,
    ),
    ["tests/js/playwright-popup.test.js", suites],
    ["Cargo.lock", suites],
    [".github/scripts/rust-pr-scope.mts", suites],
    [".github/actions/install-rust/action.yml", suites],
    [".github/workflows/ci.yml", suites],
  ] as const;
  assert.ok(triggered("docs/configuration/README.md").includes("javascript-main"));
  for (const [file, expected] of examples) assert.deepEqual(triggered(file), expected, file);
});

test("every tracked path has a main suite or an explicit documentation exemption", () => {
  const tracked = execFileSync("git", ["ls-files", "-z"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  })
    .split("\0")
    .filter(Boolean);
  assert.ok(tracked.includes("Cargo.toml"));
  const docsOnly = new Set(["CONTRIBUTING.md", "LICENSE", "REVIEW.md"]);
  const unowned = tracked.filter(
    (file) => !docsOnly.has(file) && !suites.some((name) => matches(name, file)),
  );
  assert.deepEqual(unowned, [], "add each new input to the paths of the suite that reads it");
});

test("source and quality suites include the checks that main cache warming skips", () => {
  const ci = readWorkflow(path.join(root, ".github/workflows/ci.yml")).jobs;
  const jobs = workflows.get("quality-main").jobs;
  for (const check of ci["quality-source"].steps.filter(
    (s) => s.run && /^(Test |Check |Run JavaScript)/.test(s.name),
  )) {
    const job = /JavaScript|spelling/.test(check.name) ? "javascript-quality" : "source";
    const selected = jobs[job].steps.find((item) => item.name === check.name);
    assert.equal(selected.if, undefined);
    assert.doesNotMatch(selected.run, /refs\/heads\/main/);
  }
  for (const job of ["rust-quality", "links", "ast-analysis"])
    assert.equal(jobs[job].if, undefined);
});

test("main builds the repository check with the PR analysis profile", () => {
  const ci = readWorkflow(path.join(root, ".github/workflows/ci.yml")).jobs;
  const producer = ci["linux-runtime"].steps.find(
    (step) => step.name === "Build Linux CLI and N-API addon",
  );
  const { steps } = workflows.get("quality-main").jobs["ast-analysis"];
  // The PR producer builds the addon in the same invocation.
  const [cli] = producer.run.split("\n");
  assert.equal(
    steps.find((step) => step.name === "Build checkout CLI").run,
    cli
      .replace(" -p no-mistakes-napi --lib", "")
      .replace(/ --message-format=json-render-diagnostics > "\$RUNNER_TEMP\/[\w.-]+"$/, ""),
  );
});

test("main checks the whole tree even when a pending quality run was replaced", () => {
  const { steps } = workflows.get("quality-main").jobs["ast-analysis"];
  const repository = steps.find((step) => step.name === "Check repository");
  assert.equal(repository.if, undefined);
  assert.equal(repository.run, "target/debug/no-mistakes check --timeout 90");

  const baselines = steps.find((step) => step.run?.includes("check-inline-fixture-writes.py"));
  assert.equal(baselines.if, undefined);
  assert.deepEqual(baselines.run.trim().split("\n"), [
    "python3 .ast-grep/check-inline-fixture-writes.py --require-empty-baseline",
    "python3 .ast-grep/check-raw-path-strings.py",
    "node .github/scripts/test-correspondence-baseline.mts",
  ]);
});
