import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

function runProcess(command, args, { spawn = spawnSync, ...options } = {}) {
  const result = spawn(command, args, { encoding: "utf8", maxBuffer: 1024 * 1024, ...options });
  if (result.error) throw result.error;
  return result;
}

function cargo(args, options = {}) {
  return runProcess("cargo", args, { maxBuffer: 64 * 1024 * 1024, ...options });
}

function curl(args, options = {}) {
  return runProcess("curl", args, options);
}

function publishableCrates(metadata) {
  return metadata.packages
    .filter(
      (packageInfo) => packageInfo.publish == null || packageInfo.publish.includes("crates-io"),
    )
    .map((packageInfo) => packageInfo.name);
}

function sparseIndexPath(crateName) {
  const name = crateName.toLowerCase();
  if (name.length === 1) return `1/${name}`;
  if (name.length === 2) return `2/${name}`;
  if (name.length === 3) return `3/${name.slice(0, 1)}/${name}`;
  return `${name.slice(0, 2)}/${name.slice(2, 4)}/${name}`;
}

function indexHasVersion(body, version) {
  for (const line of body.split(/\r?\n/)) {
    if (!line.trim()) continue;
    let entry;
    try {
      entry = JSON.parse(line);
    } catch (error) {
      throw new Error(`Could not parse the crates.io index response: ${error.message}`);
    }
    if (entry.vers === version) return true;
  }
  return false;
}

function cargoFailure(command, result) {
  const detail = (result.stderr || result.stdout || "").trim();
  return `cargo ${command} failed${detail ? `: ${detail}` : ` with exit ${result.status}`}`;
}

const CARGO_INDEX_TIMEOUT_RE =
  /timed out waiting for[\s\S]+to be available in registry[\s\S]+due to a timeout while waiting for published dependencies to be available/;
const CARGO_INDEX_WAITING_RE =
  /timed out waiting for ([A-Za-z0-9_-]+) v(\S+) to be available in registry/g;
const CARGO_UPLOADED_RE = /^[ \t]*Uploaded ([A-Za-z0-9_-]+) v(\S+) to registry/gm;
const ANSI_STYLE_RE = /\x1b\[[0-9;]*m/g;
const INDEX_POLL_DELAYS_MS = [1000, 2000, 4000, 8000, 15000, 30000];
const INDEX_POLL_WAIT_BUDGET_MS = 5 * 60 * 1000;
const MAX_PUBLISH_ATTEMPTS = 5;

function cargoIndexTimeout(output) {
  return CARGO_INDEX_TIMEOUT_RE.test(output);
}

function timedOutUploads(output, version, crates) {
  const uploads = new Set();
  const plainOutput = output.replace(ANSI_STYLE_RE, "");
  for (const pattern of [CARGO_UPLOADED_RE, CARGO_INDEX_WAITING_RE]) {
    for (const match of plainOutput.matchAll(pattern)) {
      if (match[2] === version && crates.includes(match[1])) uploads.add(match[1]);
    }
  }
  return [...uploads];
}

function writeCargoOutput(result) {
  process.stdout.write(result.stdout ?? "");
  process.stderr.write(result.stderr ?? "");
}

function sleepSync(milliseconds) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

function readIndexEntry(crate, version, indexFile, runCurl) {
  const url = `https://index.crates.io/${sparseIndexPath(crate)}`;
  writeFileSync(indexFile, "");
  const result = runCurl([
    "--silent",
    "--show-error",
    "--output",
    indexFile,
    "--write-out",
    "%{http_code}",
    "--connect-timeout",
    "5",
    "--max-time",
    "30",
    url,
  ]);
  if (result.status !== 0) {
    const detail = (result.stderr || "").trim();
    throw new Error(
      `Could not read the crates.io index for ${crate} at ${url}${detail ? `: ${detail}` : ""}`,
    );
  }
  const status = result.stdout.trim();
  if (status === "200") return indexHasVersion(readFileSync(indexFile, "utf8"), version);
  if (status === "404") return false;
  throw new Error(`crates.io index lookup for ${crate} returned HTTP ${status}`);
}

function scanIndex(crates, version, indexFile, runCurl) {
  const excluded = [];
  const pending = [];
  for (const crate of crates) {
    if (readIndexEntry(crate, version, indexFile, runCurl)) {
      console.log(`${crate} ${version} is already in the crates.io index; skipping`);
      excluded.push(crate);
    } else {
      pending.push(crate);
    }
  }
  return { excluded, pending };
}

function publishCargo(
  version,
  {
    runCargo = cargo,
    runCurl = curl,
    tempRoot = os.tmpdir(),
    writeOutput = writeCargoOutput,
    sleep = sleepSync,
  } = {},
) {
  const metadata = runCargo(["metadata", "--locked", "--no-deps", "--format-version", "1"]);
  if (metadata.status !== 0) throw new Error(cargoFailure("metadata", metadata));
  const crates = publishableCrates(JSON.parse(metadata.stdout));
  if (crates.length === 0)
    throw new Error("No crates.io-publishable Cargo workspace packages found");

  const tempDirectory = mkdtempSync(path.join(tempRoot, "crates-index-"));
  try {
    const indexFile = path.join(tempDirectory, "index");
    let acceptedUploads = [];
    let publishAttempts = 0;
    let timeoutStatus = 1;
    let waitRound = 0;
    let waitedMs = 0;
    while (publishAttempts < MAX_PUBLISH_ATTEMPTS) {
      const { excluded, pending } = scanIndex(crates, version, indexFile, runCurl);
      const missingAccepted = acceptedUploads.filter((crate) => pending.includes(crate));
      if (missingAccepted.length > 0) {
        if (waitedMs >= INDEX_POLL_WAIT_BUDGET_MS) {
          console.log(
            `crates.io still does not list accepted upload(s) ${missingAccepted.join(" ")}; not retrying because another upload would conflict`,
          );
          return { exitCode: timeoutStatus, pending, excluded };
        }
        const delay = Math.min(
          INDEX_POLL_DELAYS_MS[Math.min(waitRound, INDEX_POLL_DELAYS_MS.length - 1)],
          INDEX_POLL_WAIT_BUDGET_MS - waitedMs,
        );
        waitRound += 1;
        waitedMs += delay;
        console.log(
          `Waiting ${delay}ms for crates.io to index accepted upload(s): ${missingAccepted.join(" ")}`,
        );
        sleep(delay);
        continue;
      }
      waitRound = 0;
      waitedMs = 0;
      acceptedUploads = [];

      if (pending.length === 0) {
        console.log(`Every publishable Cargo crate already has ${version} in the crates.io index`);
        return { exitCode: 0, pending, excluded };
      }

      publishAttempts += 1;
      console.log(
        `Publishing ${pending.length} Cargo crate(s) at ${version}: ${pending.join(" ")}`,
      );
      const args = ["publish", "--locked", "--workspace", "--no-verify"];
      for (const crate of excluded) args.push("--exclude", crate);
      const publish = runCargo(args);
      writeOutput(publish);
      if (publish.status === 0) return { exitCode: 0, pending, excluded };
      const output = `${publish.stdout ?? ""}\n${publish.stderr ?? ""}`;
      if (!cargoIndexTimeout(output) || publishAttempts === MAX_PUBLISH_ATTEMPTS) {
        return { exitCode: publish.status ?? 1, pending, excluded };
      }
      acceptedUploads = timedOutUploads(output, version, crates);
      timeoutStatus = publish.status ?? 1;
      if (acceptedUploads.length === 0) {
        return { exitCode: timeoutStatus, pending, excluded };
      }
      console.log(
        `cargo publish hit the crates.io index-wait timeout; waiting for accepted upload(s) before attempt ${publishAttempts + 1} of ${MAX_PUBLISH_ATTEMPTS}`,
      );
    }
  } finally {
    rmSync(tempDirectory, { recursive: true, force: true });
  }
}

function main(argv, options = {}) {
  const [version] = argv.slice(2);
  if (argv.length !== 3 || !version) {
    console.error("Usage: publish-cargo.mts <version>");
    return 2;
  }
  try {
    return publishCargo(version, options).exitCode;
  } catch (error) {
    console.error(error.message);
    return 1;
  }
}

export {
  cargo,
  curl,
  indexHasVersion,
  main,
  publishableCrates,
  publishCargo,
  sleepSync,
  sparseIndexPath,
};
if (import.meta.main) process.exitCode = main(process.argv);
