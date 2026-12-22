const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const path = require("node:path");
const test = globalThis.test || require("node:test").test;

const root = path.resolve(__dirname, "../..");
const fixture = path.join(root, "fixtures/performance/value-flow-exclude/test-fixtures");
const stubBin = path.join(fixture, "bin");
const measure = path.join(root, "fixtures/performance/value-flow-exclude/measure.py");
const corpus = path.join(fixture, "harness-corpus");
const baselineRevision = "1111111111111111111111111111111111111111";
const candidateRevision = "2222222222222222222222222222222222222222";
const linux = process.platform === "linux";
const measureTimeoutMs = 20_000;

function pythonExecutable() {
  const result = spawnSync("python3", ["-c", "import sys; print(sys.executable)"], {
    encoding: "utf8",
    timeout: 5000,
  });
  return result.status === 0 ? result.stdout.trim() : null;
}

const python = linux ? pythonExecutable() : null;

function defaultMeasureEnv() {
  const currentPath = process.env.PATH ? `${path.delimiter}${process.env.PATH}` : "";
  return { ...process.env, PATH: `${stubBin}${currentPath}` };
}

function assertNotTimedOut(result, timeoutMs) {
  if (result.error && result.error.code === "ETIMEDOUT") {
    const details = [
      `measure.py timed out after ${timeoutMs}ms`,
      result.signal ? `signal=${result.signal}` : null,
      result.stderr ? `stderr:\n${result.stderr.trim()}` : null,
    ]
      .filter(Boolean)
      .join("\n");
    assert.fail(details);
  }
  if (result.error) {
    assert.fail(`measure.py failed to execute: ${result.error.message}`);
  }
}

function runMeasure(prefix, metadata, options = {}) {
  const timeout = options.timeoutMs ?? measureTimeoutMs;
  const result = spawnSync(
    python,
    [
      measure,
      corpus,
      path.join(fixture, "baseline-no-mistakes"),
      path.join(fixture, "candidate-no-mistakes"),
      prefix,
      options.baselineRevision || baselineRevision,
      options.candidateRevision || candidateRevision,
      path.join(fixture, "Cargo.lock"),
      path.join(fixture, metadata),
    ],
    {
      encoding: "utf8",
      env: options.env || defaultMeasureEnv(),
      timeout,
    },
  );
  assertNotTimedOut(result, timeout);
  return result;
}

test("valueFlowExclude measurement provenance and dotted paths", { skip: !python }, () => {
  const directory = mkdtempSync(path.join(tmpdir(), "value-flow-measurement-"));
  try {
    for (const name of ["cohort.1", "cohort.2"]) {
      const result = runMeasure(path.join(directory, name), "build-metadata.json");
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, new RegExp(`${name.replace(".", "\\.")}\\.csv`));
    }
    assert.equal(existsSync(path.join(directory, "cohort.1.csv")), true);
    assert.equal(existsSync(path.join(directory, "cohort.2.csv")), true);
    assert.equal(existsSync(path.join(directory, "cohort.1-provenance.json")), true);
    assert.equal(existsSync(path.join(directory, "cohort.2-provenance.json")), true);
    assert.equal(existsSync(path.join(directory, "cohort.csv")), false);

    const rows = readFileSync(path.join(directory, "cohort.1.csv"), "utf8").trim().split(/\r?\n/);
    assert.equal(rows.length, 33);
    const provenance = JSON.parse(
      readFileSync(path.join(directory, "cohort.1-provenance.json"), "utf8"),
    );
    const metadata = JSON.parse(readFileSync(path.join(fixture, "build-metadata.json"), "utf8"));
    assert.equal(provenance.provenanceVersion, 2);
    assert.equal(provenance.baselineRevision, baselineRevision);
    assert.equal(provenance.candidateRevision, candidateRevision);
    assert.deepEqual(provenance.builds.A, metadata.baseline);
    assert.deepEqual(provenance.builds.B, metadata.candidate);
    assert.match(provenance.binaryHashes.A, /^[0-9a-f]{64}$/);
    assert.match(provenance.binaryHashes.B, /^[0-9a-f]{64}$/);
    assert.deepEqual(Object.keys(provenance.inputFiles).sort(), [
      "flow.yml",
      "skip.yml",
      "src/app.mts",
      "src/vendor.min.js",
    ]);
    assert.match(provenance.measurementHost.rustc, /^rustc /);
    assert.match(provenance.measurementHost.cargo, /^cargo /);
    assert.equal(provenance.rustc, undefined);
    assert.equal(provenance.cargo, undefined);
    assert.equal(provenance.buildCommand, undefined);
    assert.equal(provenance.buildProfile, undefined);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test(
  "valueFlowExclude measurement rejects provenance counter-fixtures before output",
  { skip: !python },
  () => {
    const directory = mkdtempSync(path.join(tmpdir(), "value-flow-measurement-invalid-"));
    try {
      const wrongRevision = runMeasure(
        path.join(directory, "wrong"),
        "build-metadata-wrong-revision.json",
      );
      assert.notEqual(wrongRevision.status, 0);
      assert.match(wrongRevision.stderr, /candidate\.sourceRevision does not match/);
      assert.equal(wrongRevision.stdout, "");

      const wrongBinary = runMeasure(
        path.join(directory, "binary"),
        "build-metadata-wrong-binary.json",
      );
      assert.notEqual(wrongBinary.status, 0);
      assert.match(
        wrongBinary.stderr,
        /candidate\.binarySha256 does not match the candidate executable/,
      );
      assert.equal(wrongBinary.stdout, "");

      const missingCandidate = runMeasure(
        path.join(directory, "missing"),
        "build-metadata-missing-candidate.json",
      );
      assert.notEqual(missingCandidate.status, 0);
      assert.match(missingCandidate.stderr, /build metadata must contain exactly/);
      assert.equal(missingCandidate.stdout, "");

      const shortRevision = runMeasure(path.join(directory, "short"), "build-metadata.json", {
        baselineRevision: "1111111",
      });
      assert.notEqual(shortRevision.status, 0);
      assert.match(
        shortRevision.stderr,
        /baseline revision must be a full lowercase hexadecimal revision/,
      );
      assert.equal(shortRevision.stdout, "");
      assert.deepEqual(readdirSync(directory), []);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  },
);

test("valueFlowExclude measurement reports subprocess timeouts with the limit", () => {
  const timeoutError = Object.assign(new Error("spawnSync python3 ETIMEDOUT"), {
    code: "ETIMEDOUT",
  });
  assert.throws(
    () =>
      assertNotTimedOut(
        { error: timeoutError, status: null, signal: "SIGTERM", stdout: "", stderr: "" },
        measureTimeoutMs,
      ),
    new RegExp(`measure\\.py timed out after ${measureTimeoutMs}ms`),
  );
});

test(
  "valueFlowExclude measurement collects host provenance before sampling",
  { skip: !python },
  () => {
    const directory = mkdtempSync(path.join(tmpdir(), "value-flow-measurement-host-"));
    try {
      const result = runMeasure(path.join(directory, "cohort"), "build-metadata.json", {
        env: { ...process.env, PATH: "" },
      });
      assert.notEqual(result.status, 0);
      assert.match(
        result.stderr,
        /required measurement-host provenance command failed: rustc --version/,
      );
      assert.equal(result.stdout, "");
      assert.deepEqual(readdirSync(directory), []);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  },
);
