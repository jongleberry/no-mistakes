import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  readFileSync,
  existsSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { unreferencedSnapshots, snapshotFiles } from "./rust-snapshot-references.mts";

const root = path.resolve(import.meta.dirname, "../..");
const fixture = path.join(root, "test-cases/rust-validation/fixture/bin");
const run = (args, status = "0") =>
  spawnSync("bash", [".github/scripts/rust-validation.sh", ...args], {
    cwd: root,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${fixture}${path.delimiter}${process.env.PATH}`,
      RUST_VALIDATION_FIXTURE_STATUS: status,
    },
  });

for (const [mode, targets] of Object.entries({
  build: ["--lib", "--bins", "--tests", "--no-run"],
  test: ["--lib", "--bins", "--tests"],
  doc: ["--doc"],
})) {
  test(`${mode} uses the locked all-feature workspace scope`, () => {
    const result = run([mode]);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.stdout.trim().split("\n"), [
      "test",
      "--locked",
      "--workspace",
      "--all-features",
      ...targets,
    ]);
  });
}
test("doc-build warms the library build without combining --doc and --no-run", () => {
  const result = run(["doc-build"]);
  assert.equal(result.status, 0, result.stderr);
  const args = result.stdout.trim().split("\n");
  assert.deepEqual(args, [
    "build",
    "--locked",
    "--workspace",
    "--all-features",
    "--lib",
    "--tests",
  ]);
  assert.ok(!(args.includes("--doc") && args.includes("--no-run")));
});
test("doc respects COVERAGE_PACKAGES without narrowing doc-build", (t) => {
  const cargoOnlyBin = mkdtempSync(path.join(tmpdir(), "rust-validation-cargo-"));
  t.after(() => rmSync(cargoOnlyBin, { recursive: true, force: true }));
  const metadataJson = JSON.stringify({
    packages: [
      { name: "no-mistakes-lockfile", targets: [{ kind: ["rlib"], doctest: true }] },
      {
        name: "no-mistakes",
        targets: [
          { kind: ["rlib"], doctest: true },
          { kind: ["bin"], doctest: false },
        ],
      },
      { name: "bin-only", targets: [{ kind: ["bin"], doctest: false }] },
    ],
  });
  writeFileSync(
    path.join(cargoOnlyBin, "cargo"),
    `#!/usr/bin/env bash\nif [[ "$1" == metadata ]]; then printf '%s\\n' ${JSON.stringify(metadataJson)}; exit 0; fi\nprintf '%s\\n' "$@"\nexit "\${RUST_VALIDATION_FIXTURE_STATUS:-0}"\n`,
  );
  chmodSync(path.join(cargoOnlyBin, "cargo"), 0o755);
  const runWithRealNode = (args, env = {}) =>
    spawnSync("bash", [".github/scripts/rust-validation.sh", ...args], {
      cwd: root,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${cargoOnlyBin}${path.delimiter}${process.env.PATH}`,
        RUST_VALIDATION_FIXTURE_STATUS: "0",
        ...env,
      },
    });

  const nullDoc = runWithRealNode(["doc"], { COVERAGE_PACKAGES: "null" });
  assert.equal(nullDoc.status, 0, nullDoc.stderr);
  assert.deepEqual(nullDoc.stdout.trim().split("\n"), [
    "test",
    "--locked",
    "--workspace",
    "--all-features",
    "--doc",
  ]);

  const scopedDoc = runWithRealNode(["doc"], {
    COVERAGE_PACKAGES: '["no-mistakes-lockfile","no-mistakes"]',
  });
  assert.equal(scopedDoc.status, 0, scopedDoc.stderr);
  assert.deepEqual(scopedDoc.stdout.trim().split("\n"), [
    "test",
    "--locked",
    "-p",
    "no-mistakes-lockfile",
    "-p",
    "no-mistakes",
    "--all-features",
    "--doc",
  ]);

  const emptyDoc = runWithRealNode(["doc"], { COVERAGE_PACKAGES: '["bin-only"]' });
  assert.equal(emptyDoc.status, 0, emptyDoc.stderr);
  assert.match(emptyDoc.stdout, /No selected package has a doctest target/);

  const mainDocBuild = runWithRealNode(["doc-build"], {
    COVERAGE_PACKAGES: '["no-mistakes-lockfile"]',
  });
  assert.equal(mainDocBuild.status, 0, mainDocBuild.stderr);
  assert.deepEqual(mainDocBuild.stdout.trim().split("\n"), [
    "build",
    "--locked",
    "--workspace",
    "--all-features",
    "--lib",
    "--tests",
  ]);

  const invalid = runWithRealNode(["doc"], { COVERAGE_PACKAGES: "[]" });
  assert.notEqual(invalid.status, 0);
  assert.equal(invalid.stdout, "");
});
test("invalid modes and additional arguments fail before invoking cargo", () => {
  for (const args of [[], ["other"], ["test", "--release"]]) {
    const result = run(args);
    assert.equal(result.status, 2);
    assert.equal(result.stdout, "");
  }
});
test("cargo failures propagate", () => assert.equal(run(["test"], "17").status, 17));

test("clock policy enforces aliases and documented exemptions", () => {
  const result = spawnSync("bash", [".github/scripts/rust-lint-policy.sh"], {
    cwd: root,
    encoding: "utf8",
    timeout: 90_000,
  });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stderr, /cargo-lint-policy-fixture/);
});
test("orphan snapshot audit failures propagate after successful tests", () => {
  const result = spawnSync("bash", [".github/scripts/rust-validation.sh", "test"], {
    cwd: root,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${fixture}${path.delimiter}${process.env.PATH}`,
      RUST_VALIDATION_FIXTURE_STATUS: "0",
      RUST_VALIDATION_FIXTURE_SNAPSHOT_STATUS: "19",
    },
  });
  assert.equal(result.status, 19, result.stderr);
});

const snapshotFixture = path.join(root, "test-cases/rust-snapshot-references/fixture");
const copySnapshotFixture = (destination) => {
  cpSync(snapshotFixture, destination, { recursive: true });
  for (const crate of ["no-mistakes-postgres-engine", "no-mistakes-rules-actions"]) {
    const directory = path.join(destination, "crates", crate);
    renameSync(path.join(directory, "Cargo.toml.fixture"), path.join(directory, "Cargo.toml"));
    renameSync(path.join(directory, "src/lib.rs.fixture"), path.join(directory, "src/lib.rs"));
  }
};
const auditWorkspace = (packages) => {
  const directory = mkdtempSync(path.join(tmpdir(), "rust-snapshot-audit-"));
  try {
    const workspace = path.join(directory, "workspace");
    copySnapshotFixture(workspace);
    const references = path.join(workspace, "empty-references.txt");
    writeFileSync(references, "");
    return spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "rust-snapshot-references.mts"), references],
      {
        cwd: workspace,
        encoding: "utf8",
        env: { ...process.env, COVERAGE_PACKAGES: JSON.stringify(packages) },
      },
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
};

test("actions contract outputs are not audited as cross-crate Rust snapshots", () => {
  const result = auditWorkspace(["no-mistakes-rules-actions"]);
  assert.equal(result.status, 0, result.stderr);
});

test("dedicated cross-crate snapshot owners remain audited", () => {
  const result = auditWorkspace(["no-mistakes-postgres-engine"]);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /postgres_positional_suffixes_direct\.snap/);
  assert.match(result.stderr, /postgres_positional_suffixes_parameterized\.snap/);
});

const snapshotCases = JSON.parse(readFileSync(path.join(snapshotFixture, "cases.json"), "utf8"));
for (const scenario of snapshotCases) {
  test(`snapshot references: ${scenario.name}`, () => {
    const absolute = (files) => files.map((file) => path.join(snapshotFixture, file));
    assert.deepEqual(
      unreferencedSnapshots(absolute(scenario.files), absolute(scenario.references), [
        path.join(snapshotFixture, "member"),
      ]),
      absolute(scenario.expected),
    );
  });
}
test("release archives retain orphan auditing and ignore generated snapshots", () => {
  const archive = mkdtempSync(path.join(tmpdir(), "rust-snapshot-archive-"));
  try {
    copySnapshotFixture(archive);
    renameSync(path.join(archive, ".gitignore.fixture"), path.join(archive, ".gitignore"));
    renameSync(path.join(archive, "ignored.snap.fixture"), path.join(archive, "ignored.snap"));
    const files = snapshotFiles(archive);
    const relative = (items) =>
      items.map((file) => path.relative(archive, file).split(path.sep).join("/")).sort();
    assert.deepEqual(relative(files), [
      "crates/no-mistakes/tests/common/snapshots/postgres_positional_suffixes_direct.snap",
      "crates/no-mistakes/tests/common/snapshots/postgres_positional_suffixes_parameterized.snap",
      "member/snapshots/orphan.snap",
      "member/snapshots/used.snap",
      "outside/snapshots/fixture.snap",
      "test-cases/rules/github-actions-composite-step-schema/contract-output.snap",
      "test-cases/rules/github-actions-download-integrity/contract-output.snap",
      "test-cases/rules/github-actions-max-inline-script-lines/contract-output.snap",
      "test-cases/rules/github-actions-script-expressions/contract-output.snap",
      "test-cases/rules/github-actions-test-timeout-literals/contract-output.snap",
    ]);
    assert.deepEqual(
      relative(
        unreferencedSnapshots(
          files,
          [path.join(archive, "member/snapshots/used.snap")],
          [path.join(archive, "member")],
        ),
      ),
      ["member/snapshots/orphan.snap"],
    );
    const audit = (references, packages) =>
      spawnSync(
        process.execPath,
        [
          path.join(import.meta.dirname, "rust-snapshot-references.mts"),
          path.join(archive, references),
        ],
        {
          cwd: archive,
          encoding: "utf8",
          env: { ...process.env, COVERAGE_PACKAGES: packages ?? "null" },
        },
      );
    const orphan = audit("orphan-references.txt");
    assert.equal(orphan.status, 1, orphan.stderr);
    assert.match(
      orphan.stderr,
      /Unreferenced Rust snapshots[\s\S]*member\/snapshots\/orphan\.snap/,
    );
    const scopedOrphan = audit("orphan-references.txt", '["snapshot-reference-fixture"]');
    assert.equal(scopedOrphan.status, 1, scopedOrphan.stderr);
    assert.match(scopedOrphan.stderr, /member\/snapshots\/orphan\.snap/);
    const invalid = audit("orphan-references.txt", '["different-package"]');
    assert.equal(invalid.status, 1, invalid.stderr);
    assert.match(invalid.stderr, /package outside the workspace/);
    const complete = audit("all-references.txt");
    assert.equal(complete.status, 0, complete.stderr);
    assert.equal(existsSync(path.join(archive, ".git")), false);
  } finally {
    rmSync(archive, { recursive: true, force: true });
  }
});
test("development and test profiles omit debugger symbols by default", () => {
  const manifest = readFileSync(path.join(root, "Cargo.toml"), "utf8");
  for (const profile of ["dev", "test"]) {
    const block = manifest.split(`[profile.${profile}]`)[1]?.split("[")[0];
    assert.match(block ?? "", /^debug = 0$/m);
  }
});
test("release retains the shared all-feature test and doctest scopes", () => {
  const workflow = readFileSync(path.join(root, ".github/workflows/release.yml"), "utf8");
  const body = workflow.split("\n  validate-rust:\n")[1].split(/\n  [a-z][a-z-]*:\n/)[0];
  for (const mode of [
    "build",
    "test-unit",
    "test-integration-postgres",
    "test-integration-rules",
    "test-integration-rest",
    "doc",
  ])
    assert.ok(
      body.includes(
        `bash "$RUNNER_TEMP/validation-tools/.github/scripts/rust-validation.sh" ${mode}\n`,
      ),
    );
  assert.ok(
    workflow.includes(
      'node --test "$RUNNER_TEMP/validation-tools/.github/scripts/rust-validation.test.mts"',
    ),
  );
  assert.match(
    workflow,
    /cargo clippy --locked --workspace --all-targets --all-features -- -D warnings/,
  );
  for (const [, value] of workflow.matchAll(/CARGO_PROFILE_(?:DEV|TEST)_DEBUG: (.+)/g))
    assert.equal(value, '"0"');
});

test("pre-push skips Clippy and keeps cargo fmt check", () => {
  const hook = readFileSync(path.join(root, ".husky/pre-push"), "utf8");
  assert.doesNotMatch(hook, /cargo clippy/);
  assert.doesNotMatch(hook, /rust-clippy-scope\.mts/);
  assert.match(hook, /cargo fmt --all -- --check/);
});

test("pre-push accepts a branch behind main and compares it from the merge base", () => {
  const directory = mkdtempSync(path.join(tmpdir(), "pre-push-behind-"));
  const git = (...args) => {
    const result = spawnSync("git", args, { cwd: directory, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const commit = (message) => {
    git(
      "-c",
      "user.name=Sample Contributor",
      "-c",
      "user.email=sample@example.test",
      "-c",
      "core.hooksPath=unused-hooks",
      "commit",
      "--allow-empty",
      "--no-gpg-sign",
      "-m",
      message,
    );
    return git("rev-parse", "HEAD");
  };
  try {
    git("init", "--initial-branch=main", "--template=");
    const fork = commit("Where the branch left main");
    git("switch", "-c", "topic");
    const head = commit("Topic commit");
    git("switch", "main");
    commit("Newer main");
    git("switch", "topic");

    const bin = path.join(directory, "node_modules/.bin");
    mkdirSync(bin, { recursive: true });
    const stub = path.join(root, "test-cases/rust-validation/fixture/pre-push-tool.sh");
    for (const tool of ["ast-grep", "cargo", "node", "oxfmt", "oxlint", "pnpm", "python3"]) {
      cpSync(stub, path.join(bin, tool));
      chmodSync(path.join(bin, tool), 0o755);
    }
    const log = path.join(directory, "calls.log");
    const push = spawnSync("sh", [path.join(root, ".husky/pre-push"), "sample", directory], {
      cwd: directory,
      input: `refs/heads/topic ${head} refs/heads/topic ${"0".repeat(40)}\n`,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${bin}${path.delimiter}${process.env.PATH}`,
        PRE_PUSH_LOG: log,
      },
    });
    assert.equal(push.status, 0, push.stdout + push.stderr);
    const calls = readFileSync(log, "utf8").split("\n");
    for (const call of [
      `python3 .ast-grep/check-inline-fixture-writes.py --base ${fork}`,
      `python3 .ast-grep/check-raw-path-strings.py --base ${fork}`,
      `python3 .ast-grep/check-included-rust.py --base ${fork}`,
      "cargo fmt --all -- --check",
    ])
      assert.ok(calls.includes(call), `missing ${call} in:\n${calls.join("\n")}`);
    for (const call of calls) {
      assert.doesNotMatch(call, /^cargo clippy\b/, `unexpected clippy call: ${call}`);
      assert.doesNotMatch(call, /rust-clippy-scope\.mts/, `unexpected scope call: ${call}`);
    }
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("release validation tools come from the workflow without replacing tagged Rust source", () => {
  const workflow = readFileSync(path.join(root, ".github/workflows/release.yml"), "utf8");
  const body = workflow.split("\n  validate-rust:\n")[1].split(/\n  [a-z][a-z-]*:\n/)[0];
  const checkout = body
    .split("- name: Checkout validation tooling\n")[1]
    ?.split("\n      - name:")[0];
  assert.ok(checkout);
  assert.match(checkout, /ref: \$\{\{ github\.workflow_sha \}\}/);
  assert.match(checkout, /path: validation-tools/);
  assert.match(checkout, /persist-credentials: false/);
  assert.match(checkout, /fetch-depth: 1/);
  assert.doesNotMatch(checkout, /sparse-checkout/);
  assert.doesNotMatch(body, /working-directory:/);
  for (const profile of ["DEV", "TEST"])
    assert.match(body, new RegExp(`CARGO_PROFILE_${profile}_DEBUG: "0"`));
});

test("release isolates workflow tooling before validating tagged source", () => {
  const workflow = readFileSync(path.join(root, ".github/workflows/release.yml"), "utf8");
  const body = workflow.split("\n  validate-rust:\n")[1].split(/\n  [a-z][a-z-]*:\n/)[0];
  const checkout = body.indexOf("- name: Checkout validation tooling\n");
  const isolation = body.indexOf("- name: Isolate validation tooling\n");
  const validation = body.indexOf("- name: Check Rust validation parity\n");
  assert.ok(checkout >= 0 && isolation > checkout && validation > isolation);
  assert.match(body, /run: mv -- validation-tools "\$RUNNER_TEMP\/validation-tools"/);
  assert.doesNotMatch(body, /run: (?:bash|node --test) validation-tools\//);
});

test("shared tooling validates a historical release directory without local helpers", () => {
  const historical = path.join(root, "test-cases/rust-validation/fixture/historical-release");
  assert.equal(existsSync(path.join(historical, ".github/scripts/rust-validation.sh")), false);
  const result = spawnSync(
    "bash",
    [path.join(root, ".github/scripts/rust-validation.sh"), "test"],
    {
      cwd: historical,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${fixture}${path.delimiter}${process.env.PATH}`,
        RUST_VALIDATION_FIXTURE_PRINT_CWD: "1",
        RUST_VALIDATION_FIXTURE_STATUS: "0",
      },
    },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout.trim().split("\n")[0], historical);
});

test("pre-push enforces the same documentation spelling scope as CI", () => {
  const hook = readFileSync(path.join(root, ".husky/pre-push"), "utf8");
  assert.match(hook, /pnpm run lint:spell/);
  const workflow = readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8");
  assert.match(workflow, /pnpm run lint:spell/);
  assert.match(hook, /wait "\$pid_cspell" \|\| fail=1/);
});
