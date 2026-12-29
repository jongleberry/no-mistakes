import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { cargo, curl, main, publishCargo, sleepSync, sparseIndexPath } from "./publish-cargo.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const metadataFixture = readFileSync(
  path.join(root, ".github/scripts/fixtures/publish-cargo/metadata-partial.json"),
  "utf8",
);
const cargoIndexTimeoutLog = readFileSync(
  path.join(root, ".github/scripts/fixtures/publish-cargo/cargo-index-timeout.log"),
  "utf8",
);
const cargoUploadConflictLog = readFileSync(
  path.join(root, ".github/scripts/fixtures/publish-cargo/cargo-upload-conflict.log"),
  "utf8",
);
const cargoMultipleUploadTimeoutLog = readFileSync(
  path.join(
    root,
    ".github/scripts/fixtures/publish-cargo/cargo-index-timeout-multiple-uploads.log",
  ),
  "utf8",
).replace("    Uploaded alpha", "\u001b[1m\u001b[92m    Uploaded\u001b[0m alpha");
const alphaIndexTimeoutLog = cargoIndexTimeoutLog
  .replaceAll("no-mistakes-rules-actions", "alpha")
  .replaceAll("v0.110.0", "v1.2.3");

function harness(metadata, index) {
  const cargo = [];
  const urls = [];
  return {
    cargo,
    urls,
    runCargo(args) {
      cargo.push(args);
      if (args[0] === "metadata") return { status: 0, stdout: metadata, stderr: "" };
      const attempt = cargo.filter((call) => call[0] === "publish").length - 1;
      return (
        index.publishResults?.[attempt] ?? {
          status: index.publishStatus ?? 0,
          stdout: "",
          stderr: "",
        }
      );
    },
    writeOutput() {},
    runCurl(args) {
      const url = args.at(-1);
      urls.push(url);
      const crate = url.split("/").at(-1);
      const output = args[args.indexOf("--output") + 1];
      const versionIndex =
        typeof index.versions === "function"
          ? index.versions(urls.length - 1, url)
          : index.versions;
      const versions = versionIndex?.[crate] ?? [];
      const body = versions.map((vers) => JSON.stringify({ vers })).join("\n");
      writeFileSync(output, body ? `${body}\n` : "");
      return { status: 0, stdout: String(index.status?.[crate] ?? 200), stderr: "" };
    },
  };
}

function publishWithFixture(index, options = {}) {
  const mocks = { ...harness(metadataFixture, index), ...options };
  const result = publishCargo("1.2.3", mocks);
  return { result, ...mocks };
}

test("excludes indexed versions and publishes the remaining workspace in one cargo command", () => {
  const { result, cargo, urls } = publishWithFixture({
    versions: { alpha: ["1.2.2", "1.2.3"], restricted: ["1.2.3"] },
    status: { gamma: 404 },
  });

  assert.equal(result.exitCode, 0);
  assert.deepEqual(cargo, [
    ["metadata", "--locked", "--no-deps", "--format-version", "1"],
    [
      "publish",
      "--locked",
      "--workspace",
      "--no-verify",
      "--exclude",
      "alpha",
      "--exclude",
      "restricted",
    ],
  ]);
  assert.deepEqual(result.pending, ["beta", "gamma"]);
  assert.deepEqual(result.excluded, ["alpha", "restricted"]);
  assert.equal(urls.length, 4);
  assert.ok(urls.every((url) => !url.endsWith("unpublishable") && !url.endsWith("other-registry")));
});

test("does not invoke cargo publish when every version is already indexed", () => {
  const { result, cargo } = publishWithFixture({
    versions: {
      alpha: ["1.2.3"],
      beta: ["1.2.3"],
      gamma: ["1.2.3"],
      restricted: ["1.2.3"],
    },
  });

  assert.equal(result.exitCode, 0);
  assert.deepEqual(cargo, [["metadata", "--locked", "--no-deps", "--format-version", "1"]]);
  assert.deepEqual(result.pending, []);
  assert.deepEqual(result.excluded, ["alpha", "beta", "gamma", "restricted"]);
});

test("uses the Cargo sparse-index layout for short and long crate names", () => {
  assert.deepEqual(["a", "bb", "ccc", "dddd", "no-mistakes", "LongName"].map(sparseIndexPath), [
    "1/a",
    "2/bb",
    "3/c/ccc",
    "dd/dd/dddd",
    "no/-m/no-mistakes",
    "lo/ng/longname",
  ]);
});

test("fails closed on an index lookup error before publishing", () => {
  const mocks = harness(metadataFixture, { status: { alpha: 500 } });
  assert.throws(
    () => publishCargo("1.2.3", mocks),
    /crates\.io index lookup for alpha returned HTTP 500/,
  );
  assert.deepEqual(mocks.cargo, [["metadata", "--locked", "--no-deps", "--format-version", "1"]]);
});

test("fails closed on a malformed index response before publishing", () => {
  const mocks = harness(metadataFixture, {});
  mocks.runCurl = (args) => {
    writeFileSync(args[args.indexOf("--output") + 1], "not json\n");
    return { status: 0, stdout: "200", stderr: "" };
  };
  assert.throws(
    () => publishCargo("1.2.3", mocks),
    /Could not parse the crates\.io index response/,
  );
  assert.deepEqual(mocks.cargo, [["metadata", "--locked", "--no-deps", "--format-version", "1"]]);
});

test("propagates a cargo publish failure", () => {
  const { result, cargo } = publishWithFixture({ publishStatus: 23 });

  assert.equal(result.exitCode, 23);
  assert.deepEqual(cargo, [
    ["metadata", "--locked", "--no-deps", "--format-version", "1"],
    ["publish", "--locked", "--workspace", "--no-verify"],
  ]);
});

test("retries a crates.io index-wait timeout after rereading the sparse index", () => {
  const logs = [];
  const originalLog = console.log;
  console.log = (...args) => logs.push(args.join(" "));
  let outcome;
  try {
    outcome = publishWithFixture({
      versions: (lookup) =>
        lookup < 4 ? {} : { alpha: ["1.2.3"], beta: ["1.2.3"], restricted: ["1.2.3"] },
      publishResults: [
        { status: 1, stdout: "", stderr: alphaIndexTimeoutLog },
        { status: 0, stdout: "", stderr: "" },
      ],
    });
  } finally {
    console.log = originalLog;
  }

  assert.equal(outcome.result.exitCode, 0);
  const publishCalls = outcome.cargo.filter((args) => args[0] === "publish");
  assert.equal(publishCalls.length, 2);
  assert.deepEqual(publishCalls[1], [
    "publish",
    "--locked",
    "--workspace",
    "--no-verify",
    "--exclude",
    "alpha",
    "--exclude",
    "beta",
    "--exclude",
    "restricted",
  ]);
  assert.deepEqual(outcome.result.pending, ["gamma"]);
  assert.deepEqual(outcome.result.excluded, ["alpha", "beta", "restricted"]);
  assert.equal(outcome.urls.length, 8);
  assert.ok(
    logs.some(
      (line) => line.includes("crates.io index-wait timeout") && line.includes("attempt 2 of 5"),
    ),
  );
});

test("waits for an accepted upload to reach the index before retrying", () => {
  const delays = [];
  const outcome = publishWithFixture(
    {
      versions: (lookup, url) =>
        url.endsWith("/alpha") && lookup >= 5 ? { alpha: ["1.2.3"] } : {},
      publishResults: [
        { status: 1, stdout: "", stderr: alphaIndexTimeoutLog },
        { status: 0, stdout: "", stderr: "" },
      ],
    },
    {
      now: () => delays.reduce((a, b) => a + b, 0),
      sleep: (milliseconds) => delays.push(milliseconds),
    },
  );

  assert.equal(outcome.result.exitCode, 0);
  const publishCalls = outcome.cargo.filter((args) => args[0] === "publish");
  assert.equal(publishCalls.length, 2);
  assert.deepEqual(publishCalls[1], [
    "publish",
    "--locked",
    "--workspace",
    "--no-verify",
    "--exclude",
    "alpha",
  ]);
  assert.deepEqual(outcome.result.excluded, ["alpha"]);
  assert.deepEqual(delays, [1000]);
  assert.equal(outcome.urls.length, 12);
});

test("waits for every uploaded crate from the timed-out attempt", () => {
  const delays = [];
  const lookups = new Map();
  const outcome = publishWithFixture(
    {
      versions: (lookup, url) => {
        const crate = url.split("/").at(-1);
        const count = (lookups.get(crate) ?? 0) + 1;
        lookups.set(crate, count);
        if (crate === "alpha" && count >= 2) return { alpha: ["1.2.3"] };
        if (crate === "beta" && count >= 3) return { beta: ["1.2.3"] };
        return {};
      },
      publishResults: [
        { status: 1, stdout: "", stderr: cargoMultipleUploadTimeoutLog },
        { status: 0, stdout: "", stderr: "" },
      ],
    },
    {
      now: () => delays.reduce((a, b) => a + b, 0),
      sleep: (milliseconds) => delays.push(milliseconds),
    },
  );

  assert.equal(outcome.result.exitCode, 0);
  const publishCalls = outcome.cargo.filter((args) => args[0] === "publish");
  assert.equal(publishCalls.length, 2);
  assert.deepEqual(publishCalls[1], [
    "publish",
    "--locked",
    "--workspace",
    "--no-verify",
    "--exclude",
    "alpha",
    "--exclude",
    "beta",
  ]);
  assert.deepEqual(outcome.result.pending, ["gamma", "restricted"]);
  assert.deepEqual(delays, [1000]);
  assert.equal(outcome.urls.length, 11);
});

test("fails instead of reuploading an accepted crate that stays unindexed", () => {
  const delays = [];
  const outcome = publishWithFixture(
    {
      versions: () => ({}),
      publishResults: [
        { status: 1, stdout: "", stderr: alphaIndexTimeoutLog },
        { status: 0, stdout: "", stderr: "" },
      ],
    },
    {
      now: () => delays.reduce((a, b) => a + b, 0),
      sleep: (milliseconds) => delays.push(milliseconds),
    },
  );

  assert.equal(outcome.result.exitCode, 1);
  assert.equal(outcome.cargo.filter((args) => args[0] === "publish").length, 1);
  assert.deepEqual(
    delays,
    [1000, 2000, 4000, 8000, 15000, 30000, 30000, 30000, 30000, 30000, 30000, 30000, 30000, 25000],
  );
  assert.equal(
    delays.reduce((total, delay) => total + delay, 0),
    295000,
  );
  assert.equal(outcome.urls.length, 61);
});

test("stops when the timeout output does not identify a workspace upload", () => {
  const { result, cargo } = publishWithFixture({
    publishResults: [
      { status: 1, stdout: "", stderr: cargoIndexTimeoutLog },
      { status: 0, stdout: "", stderr: "" },
    ],
  });

  assert.equal(result.exitCode, 1);
  assert.equal(cargo.filter((args) => args[0] === "publish").length, 1);
});

test("the default index polling sleep is synchronous and bounded by its input", () => {
  assert.equal(sleepSync(0), undefined);
});

test("does not retry a cargo publish failure outside the index-wait timeout", () => {
  const { result, cargo, urls } = publishWithFixture({
    publishResults: [
      { status: 1, stdout: "", stderr: cargoUploadConflictLog },
      { status: 0, stdout: "", stderr: "" },
    ],
  });

  assert.equal(result.exitCode, 1);
  assert.equal(cargo.filter((args) => args[0] === "publish").length, 1);
  assert.equal(urls.length, 4);
});

test("bounds crates.io index-wait timeout retries", () => {
  const timedOut = { status: 1, stdout: "", stderr: alphaIndexTimeoutLog };
  const { result, cargo, urls } = publishWithFixture({
    versions: (lookup) => (lookup < 4 ? {} : { alpha: ["1.2.3"] }),
    publishResults: [timedOut, timedOut, timedOut, timedOut, timedOut, { status: 0 }],
  });

  assert.equal(result.exitCode, 1);
  assert.equal(cargo.filter((args) => args[0] === "publish").length, 5);
  assert.equal(urls.length, 17);
});

test("process wrappers use bounded UTF-8 output and propagate spawn errors", () => {
  const calls = [];
  const spawn = (command, args, options) => {
    calls.push([command, args, options]);
    return { status: 0, stdout: "", stderr: "" };
  };

  assert.equal(cargo(["metadata"], { spawn }).status, 0);
  assert.equal(curl(["--version"], { spawn }).status, 0);
  assert.equal(calls[0][0], "cargo");
  assert.equal(calls[0][2].maxBuffer, 64 * 1024 * 1024);
  assert.equal(calls[1][0], "curl");
  assert.equal(calls[1][2].encoding, "utf8");
  const missing = new Error("missing executable");
  assert.throws(() => curl([], { spawn: () => ({ error: missing }) }), /missing executable/);
});

test("publish forwards captured cargo stdout and stderr", () => {
  const writes = [];
  const stdoutWrite = process.stdout.write;
  const stderrWrite = process.stderr.write;
  const originalLog = console.log;
  const mocks = harness(metadataFixture, {});
  const runCargo = mocks.runCargo;
  mocks.runCargo = (args) =>
    args[0] === "publish"
      ? { status: 0, stdout: "cargo out", stderr: "cargo err" }
      : runCargo(args);
  delete mocks.writeOutput;
  process.stdout.write = (chunk) => {
    writes.push(["stdout", String(chunk)]);
    return true;
  };
  process.stderr.write = (chunk) => {
    writes.push(["stderr", String(chunk)]);
    return true;
  };
  console.log = () => {};
  try {
    assert.equal(publishCargo("1.2.3", mocks).exitCode, 0);
  } finally {
    process.stdout.write = stdoutWrite;
    process.stderr.write = stderrWrite;
    console.log = originalLog;
  }

  assert.ok(writes.some(([stream, chunk]) => stream === "stdout" && chunk === "cargo out"));
  assert.ok(writes.some(([stream, chunk]) => stream === "stderr" && chunk === "cargo err"));
});

test("fails when cargo metadata fails", () => {
  const mocks = harness(metadataFixture, {});
  mocks.runCargo = () => ({ status: 2, stdout: "", stderr: "lockfile would change" });

  assert.throws(() => publishCargo("1.2.3", mocks), /cargo metadata failed: lockfile would change/);
  assert.equal(mocks.urls.length, 0);
});

test("fails when no workspace crate is publishable", () => {
  const mocks = harness(JSON.stringify({ packages: [{ name: "alpha", publish: [] }] }), {});

  assert.throws(() => publishCargo("1.2.3", mocks), /No crates\.io-publishable/);
  assert.equal(mocks.urls.length, 0);
});

test("fails closed when curl cannot reach the index", () => {
  const mocks = harness(metadataFixture, {});
  mocks.runCurl = () => ({ status: 7, stdout: "", stderr: "connection refused" });

  assert.throws(
    () => publishCargo("1.2.3", mocks),
    /Could not read the crates\.io index for alpha .*connection refused/,
  );
  assert.deepEqual(mocks.cargo, [["metadata", "--locked", "--no-deps", "--format-version", "1"]]);
});

test("main validates arguments and maps failures to exit codes", () => {
  const errors = [];
  const originalError = console.error;
  console.error = (...args) => errors.push(args.join(" "));
  try {
    assert.equal(main(["node", "publish-cargo.mts"]), 2);
    assert.equal(main(["node", "publish-cargo.mts", "1.2.3"], harness(metadataFixture, {})), 0);
    const failing = harness(metadataFixture, {});
    failing.runCargo = () => ({ status: 2, stdout: "", stderr: "metadata failed" });
    assert.equal(main(["node", "publish-cargo.mts", "1.2.3"], failing), 1);
  } finally {
    console.error = originalError;
  }
  assert.deepEqual(errors, [
    "Usage: publish-cargo.mts <version>",
    "cargo metadata failed: metadata failed",
  ]);
});

test("the release workflow runs current publish tooling against the validated release commit", () => {
  const workflow = readWorkflow(path.join(root, ".github/workflows/release.yml"));
  const job = workflow.jobs["publish-cargo"];
  assert.ok(job.needs.includes("validate"));
  const publish = job.steps.find((step) => step.name === "Publish Cargo crates");
  assert.ok(
    publish.run ===
      'node "$RUNNER_TEMP/cargo-publish-tools/.github/scripts/publish-cargo.mts" "${{ needs.prepare.outputs.version }}"',
    "publish step must run the workflow-owned publish-cargo.mts against the release version",
  );
  assert.equal(publish["timeout-minutes"], 10);
  const tooling = job.steps.find((step) => step.name === "Checkout Cargo publish tooling");
  assert.equal(tooling.with.ref, "${{ github.workflow_sha }}");
  assert.equal(tooling.with["persist-credentials"], false);
  const release = job.steps.find((step) => step.name === "Checkout release commit");
  assert.equal(release.with.ref, "${{ needs.prepare.outputs.release-sha }}");
  const node = job.steps.find((step) => step.name === "Install Node.js");
  assert.match(node.uses, /^actions\/setup-node@[a-f0-9]{40}$/);
  assert.equal(node.with["node-version"], 24);
  const rust = job.steps.find((step) => step.name === "Install Rust");
  assert.equal(rust.with.toolchain, "stable");
  const stepNames = job.steps.map((step) => step.name);
  assert.ok(
    stepNames.indexOf("Isolate Cargo publish tooling") <
      stepNames.indexOf("Checkout release commit"),
  );
  assert.ok(stepNames.indexOf("Install Node.js") < stepNames.indexOf("Publish Cargo crates"));
  assert.equal(job["timeout-minutes"], 15);
});
const workflow = readWorkflow(path.join(root, ".github/workflows/release.yml"));
const steps = workflow.jobs["validate-packages"].steps;
const guard = steps.find((step) => step.name === "Check Cargo archive contents and size");

function validate(directory, version) {
  return spawnSync("bash", ["-eu", "-c", guard.run], {
    cwd: path.join(root, "fixtures/cargo-package-contents", directory),
    env: { ...process.env, RESUME_VERSION: version },
    encoding: "utf8",
  });
}

test("a workflow guard fix applies even when the prepared guard rejects the package", () => {
  const result = validate("prepared", "1.2.3");
  assert.equal(result.status, 0, result.stderr);
  const checkout = steps.find((step) => step.with?.path === "archive-tools");
  assert.equal(checkout.with.ref, "${{ github.workflow_sha }}");
  assert.equal(checkout.with["persist-credentials"], false);
  const dryRun = steps.findIndex((step) => step.run?.startsWith("cargo publish --dry-run"));
  assert.ok(dryRun >= 0 && dryRun < steps.indexOf(checkout));
  assert.ok(steps.indexOf(checkout) < steps.indexOf(guard));
});

test("only a resumed release may lack the prepared archive policy", () => {
  assert.equal(validate(".", "1.2.3").status, 0);
  assert.notEqual(validate(".", "").status, 0);
});

const chain = readFileSync(
  path.join(import.meta.dirname, "fixtures/publish-cargo/metadata-chain.json"),
  "utf8",
);

test("resumed chain waits for the build output to be indexed before publishing app", () => {
  const delays = [];
  let reads = 0;
  const mocks = harness(chain, {
    versions: (_, url) => {
      if (url.endsWith("/lib")) reads++;
      return { base: ["1.2.3"], lib: reads >= 3 ? ["1.2.3"] : ["1.2.2"] };
    },
  });
  const result = publishCargo("1.2.3", {
    ...mocks,
    now: () => delays.reduce((a, b) => a + b, 0),
    sleep: (ms) => delays.push(ms),
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(delays, [1000]);
  assert.deepEqual(
    mocks.cargo.slice(1).map((args) => args.slice(4)),
    [
      ["--exclude", "app", "--exclude", "base"],
      ["--exclude", "lib", "--exclude", "base"],
    ],
  );
});

test("a successful upload that stays invisible blocks the next batch", () => {
  const mocks = harness(chain, {});
  const delays = [];
  assert.equal(
    publishCargo("1.2.3", {
      ...mocks,
      now: () => delays.reduce((a, b) => a + b, 0),
      sleep: (ms) => delays.push(ms),
    }).exitCode,
    1,
  );
  assert.deepEqual(
    mocks.cargo.slice(1).map((args) => args.slice(4)),
    [["--exclude", "app", "--exclude", "lib"]],
  );
  assert.equal(
    delays.reduce((a, b) => a + b, 0),
    295000,
  );
});

test("cyclic metadata stops before any upload", () => {
  const cycle = readFileSync(
    path.join(import.meta.dirname, "fixtures/publish-cargo/metadata-cycle.json"),
    "utf8",
  );
  const mocks = harness(cycle, {});
  assert.throws(() => publishCargo("1.2.3", mocks), /Circular Cargo dependencies/);
  assert.equal(mocks.cargo.length, 1);
});

test("versioned path dev dependencies wait for indexing while path-only cycles are ignored", () => {
  const metadata = cargo([
    "metadata",
    "--offline",
    "--no-deps",
    "--format-version",
    "1",
    "--manifest-path",
    path.join(import.meta.dirname, "fixtures/publish-cargo/dev/Cargo.toml"),
  ]);
  assert.equal(metadata.status, 0, metadata.stderr);
  const names = JSON.parse(metadata.stdout).packages.map((pkg) => pkg.name);
  const mocks = harness(metadata.stdout, {
    versions: () =>
      Object.fromEntries(
        mocks.cargo
          .slice(1)
          .flatMap((args) =>
            names.filter((name) => !args.includes(name)).map((name) => [name, ["1.2.3"]]),
          ),
      ),
  });
  assert.equal(publishCargo("1.2.3", mocks).exitCode, 0);
  assert.deepEqual(
    mocks.cargo.slice(1).map((args) => names.filter((name) => !args.includes(name))),
    [["sample-base-7852"], ["sample-helper-7852"], ["sample-consumer-7852"]],
  );
});

test("slow sparse reads spend the wait budget without a duplicate upload", () => {
  let elapsed = 0;
  const limits = [];
  const mocks = harness(metadataFixture, {
    publishResults: [{ status: 101, stderr: alphaIndexTimeoutLog }],
  });
  const result = publishCargo("1.2.3", {
    ...mocks,
    now: () => elapsed,
    sleep: (ms) => {
      elapsed += ms;
    },
    runCurl(args) {
      if (mocks.cargo.length > 1) {
        const seconds = Number(args[args.indexOf("--max-time") + 1]);
        limits.push(seconds);
        elapsed += seconds * 1000;
      }
      return mocks.runCurl(args);
    },
  });
  assert.equal(result.exitCode, 101);
  assert.equal(mocks.cargo.length, 2);
  assert.equal(elapsed, 300000);
  assert.equal(limits.at(-2), 22);
  assert.equal(limits.at(-1), 5);
});

const backoffCases = JSON.parse(
  readFileSync(new URL("./fixtures/publish-cargo/final-backoff.json", import.meta.url), "utf8"),
);
for (const { visibleAt, exitCode, publishes } of backoffCases) {
  test(`final backoff with alpha visible at ${visibleAt}ms`, () => {
    let elapsed = 0;
    const { result, cargo } = publishWithFixture(
      {
        versions: () => (elapsed >= visibleAt ? { alpha: ["1.2.3"] } : {}),
        publishResults: [{ status: 101, stderr: alphaIndexTimeoutLog }],
      },
      {
        now: () => elapsed,
        sleep: (ms) => {
          elapsed += ms;
        },
      },
    );
    assert.equal(result.exitCode, exitCode);
    assert.equal(cargo.length - 1, publishes);
    assert.equal(elapsed, 295000);
  });
}

const betaIndexTimeoutLog = cargoIndexTimeoutLog
  .replaceAll("no-mistakes-rules-actions", "beta")
  .replaceAll("v0.110.0", "v1.2.3");
const slowEarlierCases = JSON.parse(
  readFileSync(
    new URL("./fixtures/publish-cargo/final-lookup-slow-earlier.json", import.meta.url),
    "utf8",
  ),
);
for (const scenario of slowEarlierCases) {
  test(`final lookup checks accepted upload before slow earlier crate: ${scenario.name}`, () => {
    let elapsed = 0;
    const finalScanCrates = [];
    const mocks = harness(metadataFixture, {
      versions: () => ({
        gamma: ["1.2.3"],
        restricted: ["1.2.3"],
        ...(elapsed >= scenario.visibleAt ? { alpha: ["1.2.3"], beta: ["1.2.3"] } : {}),
      }),
      publishResults: [{ status: 101, stderr: betaIndexTimeoutLog }],
    });
    const result = publishCargo("1.2.3", {
      ...mocks,
      now: () => elapsed,
      sleep: (ms) => {
        elapsed += ms;
      },
      runCurl(args) {
        const crate = args.at(-1).split("/").at(-1);
        if (elapsed >= 295000) {
          finalScanCrates.push(crate);
          if (crate === "alpha") elapsed += scenario.earlierReadMs;
        }
        return mocks.runCurl(args);
      },
    });
    assert.equal(finalScanCrates[0], "beta");
    assert.equal(result.exitCode, scenario.exitCode);
    assert.equal(mocks.cargo.length - 1, scenario.publishes);
    assert.deepEqual(result.pending, scenario.pending);
    assert.deepEqual(result.excluded, scenario.excluded);
  });
}

const reserveCrossingCases = JSON.parse(
  readFileSync(
    new URL("./fixtures/publish-cargo/reserve-crossing-slow-other.json", import.meta.url),
    "utf8",
  ),
);
for (const scenario of reserveCrossingCases) {
  test(`reserve crossing slow other crate: ${scenario.name}`, () => {
    let elapsed = 0;
    const reserveLookups = [];
    const alphaLimits = [];
    const mocks = harness(metadataFixture, {
      versions: () => ({
        gamma: ["1.2.3"],
        restricted: ["1.2.3"],
        ...(elapsed >= scenario.visibleAt
          ? {
              beta: ["1.2.3"],
              ...(scenario.alphaIndexed ? { alpha: ["1.2.3"] } : {}),
            }
          : {}),
      }),
      publishResults: [
        { status: 101, stderr: betaIndexTimeoutLog },
        { status: 0, stdout: "", stderr: "" },
      ],
    });
    const result = publishCargo("1.2.3", {
      ...mocks,
      now: () => elapsed,
      sleep: (ms) => {
        elapsed += ms;
      },
      runCurl(args) {
        const crate = args.at(-1).split("/").at(-1);
        const seconds = Number(args[args.indexOf("--max-time") + 1]);
        if (elapsed >= 295000) reserveLookups.push(crate);
        if (crate === "alpha" && elapsed === scenario.slowAtElapsed) {
          alphaLimits.push(seconds);
          // A response can reflect the index at request time, before the upload appeared.
          const stale = scenario.staleAlphaResponse && mocks.runCurl(args);
          elapsed += scenario.alphaReadMs;
          if (stale) return stale;
        }
        return mocks.runCurl(args);
      },
    });
    assert.deepEqual(alphaLimits, [25]);
    assert.equal(reserveLookups[0], "beta");
    assert.equal(result.exitCode, scenario.exitCode);
    assert.equal(mocks.cargo.length - 1, scenario.publishes);
    assert.deepEqual(result.pending, scenario.pending);
    assert.deepEqual(result.excluded, scenario.excluded);
  });
}
