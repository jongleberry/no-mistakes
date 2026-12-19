import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "../..");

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
  const run = spawnSync("bash", [".github/scripts/fixtures/install-cargo-tools.sh"], {
    cwd: root,
    env: {
      ...process.env,
      CALL_LOG: callLog,
      CHECKSUM_FAILURES: String(checksumFailures),
      CURL_FAILURES: String(curlFailures),
      CURL_FAILURE_STATUS: String(curlFailureStatus),
      CURL_HTTP_CODE: curlHttpCode,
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

export { countLines, root, runInstall };
