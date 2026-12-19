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

export { countLines, root, runInstall };
