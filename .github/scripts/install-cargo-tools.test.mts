import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";

const root = path.resolve(import.meta.dirname, "../..");
const sharedInstall = "./.github/actions/install-cargo-tools";

test("workflows use the shared retried cargo tool install", () => {
  const workflowDir = path.join(root, ".github/workflows");
  const direct = [];
  const shared = [];
  for (const file of fs.readdirSync(workflowDir).filter((name) => name.endsWith(".yml"))) {
    const workflow = parse(fs.readFileSync(path.join(workflowDir, file), "utf8"));
    for (const [jobName, job] of Object.entries(workflow.jobs ?? {})) {
      for (const step of job.steps ?? []) {
        const where = `${file}:${jobName}:${step.name}`;
        if (step.uses?.startsWith("taiki-e/install-action@")) direct.push(where);
        if (step.uses === sharedInstall) shared.push({ where, step, job });
      }
    }
  }
  assert.deepEqual(direct, [], "install-action must go through the shared retried install");
  assert.equal(shared.length, 17, "every current cargo tool install must use the shared action");
  const installer = fs.readFileSync(
    path.join(root, ".github/actions/install-cargo-tools/install.sh"),
    "utf8",
  );
  const maxAttempts = Number(installer.match(/^max_attempts=(\d+)$/m)?.[1]);
  const maxTime = Number(installer.match(/--max-time (\d+)/)?.[1]);
  const backoff = Number(installer.match(/delay=\$\(\(attempt \* (\d+)\)\)/)?.[1]);
  assert.ok(maxAttempts > 1 && maxTime > 0 && backoff > 0, "the installer keeps bounded retries");
  const retrySleep = (backoff * ((maxAttempts - 1) * maxAttempts)) / 2;
  for (const { where, step, job } of shared) {
    assert.match(
      String(job["runs-on"]),
      /ubuntu/,
      `${where} runs on the installer's supported Linux image`,
    );
    assert.equal(typeof step["timeout-minutes"], "number", `${where} keeps a step deadline`);
    assert.ok(step["timeout-minutes"] <= 5, `${where} keeps its existing short step deadline`);
    assert.match(step.with?.tool ?? "", /cargo-(nextest|llvm-cov)@\d+\.\d+\.\d+/, where);
    const specs = step.with.tool.split(",");
    const installBudget = specs.length * (maxAttempts * maxTime + retrySleep + 15);
    assert.ok(
      step["timeout-minutes"] * 60 >= installBudget,
      `${where} leaves room for the installer's bounded retries`,
    );
    for (const spec of specs) {
      const [tool, version] = spec.split("@");
      assert.ok(
        installer.includes(`${tool}:${version}:`),
        `${spec} used by ${where} needs a pinned checksum`,
      );
    }
  }
});

function runInstall({
  tools = "cargo-nextest@0.9.151",
  curlFailures = 0,
  checksumFailures = 0,
  curlFailureStatus = 28,
  curlHttpCode = "",
}) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "install-cargo-tools-test-"));
  const callLog = path.join(directory, "calls.log");
  const githubPath = path.join(directory, "github-path");
  const fixtureBinary = path.join(directory, "fixture-binary");
  fs.writeFileSync(fixtureBinary, "#!/bin/sh\nexit 0\n", { mode: 0o755 });
  const shell = `
curl_calls=0
checksum_calls=0
tar_calls=0
curl() {
  curl_calls=$((curl_calls+1))
  printf 'curl %s\n' "$*" >> "$CALL_LOG"
  output=
  while (($#)); do
    if [[ $1 == -o ]]; then
      shift
      output=$1
    fi
    shift
  done
  if (( curl_calls <= CURL_FAILURES )); then
    echo 'curl: (28) Operation timed out' >&2
    printf '%s' "$CURL_HTTP_CODE"
    return "$CURL_FAILURE_STATUS"
  fi
  printf 'archive' > "$output"
}
sha256sum() {
  checksum_calls=$((checksum_calls+1))
  printf 'sha256sum %s\n' "$*" >> "$CALL_LOG"
  input=$(cat)
  printf 'checksum %s\n' "$input" >> "$CALL_LOG"
  if (( checksum_calls <= CHECKSUM_FAILURES )); then
    echo archive: FAILED
    return 1
  fi
  echo archive: OK
}
tar() {
  tar_calls=$((tar_calls+1))
  printf 'tar %s\n' "$*" >> "$CALL_LOG"
  dest=
  archive=
  while (($#)); do
    if [[ $1 == -C ]]; then
      shift
      dest=$1
    elif [[ $1 == *.tar.gz ]]; then
      archive=$1
    fi
    shift
  done
  mock_binary=$(basename -- "$archive" .tar.gz)
  cp "$FIXTURE_BINARY" "$dest/$mock_binary"
}
sleep() {
  printf 'sleep %s\n' "$*" >> "$CALL_LOG"
}
source .github/actions/install-cargo-tools/install.sh
printf 'counts curl=%s checksum=%s tar=%s\n' "$curl_calls" "$checksum_calls" "$tar_calls" >> "$CALL_LOG"
`;
  const run = spawnSync("bash", ["-c", shell], {
    cwd: root,
    env: {
      ...process.env,
      CALL_LOG: callLog,
      CHECKSUM_FAILURES: String(checksumFailures),
      CURL_FAILURES: String(curlFailures),
      CURL_FAILURE_STATUS: String(curlFailureStatus),
      CURL_HTTP_CODE: curlHttpCode,
      FIXTURE_BINARY: fixtureBinary,
      GITHUB_PATH: githubPath,
      RUNNER_TEMP: directory,
      TOOLS: tools,
    },
    encoding: "utf8",
  });
  const calls = fs.existsSync(callLog) ? fs.readFileSync(callLog, "utf8") : "";
  return { directory, run, calls, githubPath };
}

function countLines(calls, prefix) {
  return calls.split("\n").filter((line) => line.startsWith(prefix));
}

test("install retries a stalled download with a short per-attempt bound", () => {
  const { directory, run, calls, githubPath } = runInstall({ curlFailures: 2 });
  assert.equal(run.status, 0, run.stderr);
  const attempts = countLines(calls, "curl ");
  assert.equal(attempts.length, 3, calls);
  assert.match(attempts[0], /--connect-timeout 10/);
  assert.match(attempts[0], /--speed-time 10/);
  assert.match(attempts[0], /--speed-limit 524288/);
  assert.match(attempts[0], /--max-time 35/);
  assert.deepEqual(countLines(calls, "sleep "), ["sleep 2", "sleep 4"]);
  assert.match(calls, /checksum [a-f0-9]{64} /);
  assert.deepEqual(countLines(calls, "counts "), ["counts curl=3 checksum=1 tar=1"]);
  const binary = path.join(directory, "cargo-tools/bin/cargo-nextest");
  assert.ok(fs.existsSync(binary), "nextest is installed");
  fs.accessSync(binary, fs.constants.X_OK);
  assert.equal(fs.readFileSync(githubPath, "utf8").trim(), path.dirname(binary));
});

test("install retries a checksum mismatch before extracting", () => {
  const { run, calls } = runInstall({ checksumFailures: 1 });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(countLines(calls, "curl ").length, 2, calls);
  assert.equal(countLines(calls, "sha256sum ").length, 2, calls);
  assert.deepEqual(countLines(calls, "counts "), ["counts curl=2 checksum=2 tar=1"]);
});

test("install stops after the bounded attempts without extracting", () => {
  const { run, calls } = runInstall({ curlFailures: 3 });
  assert.notEqual(run.status, 0);
  assert.equal(countLines(calls, "curl ").length, 3, calls);
  assert.equal(countLines(calls, "tar ").length, 0, calls);
  assert.match(run.stderr, /failed after 3 attempts/);
});

test("install does not retry a permanent release miss", () => {
  const { run, calls } = runInstall({
    curlFailures: 1,
    curlFailureStatus: 22,
    curlHttpCode: "404",
  });
  assert.notEqual(run.status, 0);
  assert.equal(countLines(calls, "curl ").length, 1, calls);
  assert.equal(countLines(calls, "tar ").length, 0, calls);
  assert.match(run.stderr, /not retryable/);
});

test("install retries a transient release service response", () => {
  const { run, calls } = runInstall({
    curlFailures: 2,
    curlFailureStatus: 22,
    curlHttpCode: "429",
  });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(countLines(calls, "curl ").length, 3, calls);
  assert.deepEqual(countLines(calls, "counts "), ["counts curl=3 checksum=1 tar=1"]);
});

test("install accepts the comma-separated coverage tool list", () => {
  const { directory, run, calls } = runInstall({
    tools: "cargo-llvm-cov@0.9.0,cargo-nextest@0.9.151",
  });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(countLines(calls, "curl ").length, 2, calls);
  assert.equal(countLines(calls, "tar ").length, 2, calls);
  assert.ok(fs.existsSync(path.join(directory, "cargo-tools/bin/cargo-llvm-cov")));
  assert.ok(fs.existsSync(path.join(directory, "cargo-tools/bin/cargo-nextest")));
});
