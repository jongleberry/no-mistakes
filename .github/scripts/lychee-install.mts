import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import { parse } from "yaml";

const root = path.resolve(import.meta.dirname, "../..");
export const version = parse(
  fs.readFileSync(path.join(root, ".github/actions/install-lychee/action.yml"), "utf8"),
).inputs.version.default;
const fixture = path.join(root, "test-cases/ci/lychee-install");
const gatewayFixture = path.join(root, "test-cases/ci/lychee-gateway");

function lines(calls, prefix) {
  return calls.split("\n").filter((line) => line.startsWith(prefix));
}

function optionalRead(file) {
  return fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
}

function runInstall({
  curlFailures = 0,
  checksumFailures = 0,
  curlFailureStatus = 28,
  curlHttpCode = "",
} = {}) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "install-lychee-test-"));
  const callLog = path.join(directory, "calls.log");
  const githubPath = path.join(directory, "github-path");
  const run = spawnSync("bash", ["test-cases/ci/lychee-install/install-harness.sh"], {
    cwd: root,
    env: {
      ...process.env,
      CALL_LOG: callLog,
      CHECKSUM_FAILURES: String(checksumFailures),
      CURL_FAILURES: String(curlFailures),
      CURL_FAILURE_STATUS: String(curlFailureStatus),
      CURL_HTTP_CODE: curlHttpCode,
      GITHUB_PATH: githubPath,
      LYCHEE_VERSION: version,
      RUNNER_TEMP: directory,
    },
    encoding: "utf8",
  });
  const calls = optionalRead(callLog);
  return { directory, run, calls, githubPath };
}

function runChecker({ reportFixture, exit = "2", failIfEmpty = "false" }) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "run-lychee-test-"));
  const bin = path.join(directory, "bin");
  fs.mkdirSync(bin);
  fs.symlinkSync(path.join(gatewayFixture, "fake-lychee.sh"), path.join(bin, "lychee"));
  const report = path.join(directory, "lychee", "out.md");
  const summary = path.join(directory, "summary.md");
  const run = spawnSync("bash", [".github/scripts/run-lychee.sh"], {
    cwd: root,
    env: {
      ...process.env,
      PATH: `${bin}:${process.env.PATH}`,
      GITHUB_REPOSITORY: "jongleberry/no-mistakes",
      GITHUB_RUN_ID: "123",
      GITHUB_STEP_SUMMARY: summary,
      LYCHEE_ARGS: "--no-progress README.md",
      LYCHEE_REPORT: report,
      LYCHEE_FAIL_IF_EMPTY: failIfEmpty,
      LYCHEE_FAKE_ARGV: path.join(directory, "argv"),
      LYCHEE_FAKE_COUNT: path.join(directory, "count"),
      LYCHEE_FAKE_EXIT: exit,
      LYCHEE_FAKE_FAILURE: reportFixture,
      LYCHEE_FAKE_NO_REPORT: "0",
      LYCHEE_FAKE_SUCCESS: reportFixture,
      LYCHEE_FAKE_SUCCEED_ON: exit === "0" ? "1" : "9",
    },
    encoding: "utf8",
  });
  return {
    run,
    report: optionalRead(report),
    summary: optionalRead(summary),
    count: optionalRead(path.join(directory, "count")).trim(),
    argv: optionalRead(path.join(directory, "argv")),
  };
}

export { fixture, gatewayFixture, lines, root, runChecker, runInstall };
