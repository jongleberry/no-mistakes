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
const FINAL_LOOKUP_MS = 5000;
const INDEX_POLL_DELAYS_MS = [1000, 2000, 4000, 8000, 15000, 30000];
const INDEX_POLL_WAIT_BUDGET_MS = 5 * 60 * 1000;
const MAX_PUBLISH_ATTEMPTS = 5;

// https://crates.io/docs/rate-limits — first publications and updates have separate buckets.
const NEW_NAME_BURST = 5;
const NEW_NAME_INTERVAL_MS = 10 * 60 * 1000;
const UPDATE_INTERVAL_MS = 60 * 1000;
// Leave ten of the workflow's fifty minutes for Cargo and sparse-index reads.
const MAX_RATE_WAIT_MS = 40 * 60 * 1000;

function retryDelay(output, wallNow, fallback) {
  const plain = output.replace(ANSI_STYLE_RE, "");
  if (!/\b(?:status |HTTP(?:\/\S+)?\s+|got )429\b|\b429 Too Many Requests\b/i.test(plain))
    return null;
  const hint = /(?:retry-after:\s*|try again after )(.+?)(?: GMT| UTC|$)/im.exec(plain);
  if (hint) {
    const delay = /^\d+$/.test(hint[1])
      ? Number(hint[1]) * 1000
      : Date.parse(hint[1] + " GMT") - wallNow();
    if (Number.isFinite(delay)) return Math.max(1000, delay);
  }
  return fallback;
}

function newNamePacer(newNames, indexed, now) {
  let available = NEW_NAME_BURST;
  let nextRefill = Infinity;
  let counted = 0;
  return (ready) => {
    if (!newNames.size) return { batch: ready };
    // Count each accepted name once, including uploads discovered on a retry.
    // Start the refill clock after confirmation so a slow upload never earns credit.
    const confirmed = [...newNames].filter((name) => indexed.has(name)).length;
    const time = now();
    if (confirmed > counted) {
      if (available === NEW_NAME_BURST) nextRefill = time + NEW_NAME_INTERVAL_MS;
      available -= confirmed - counted;
      counted = confirmed;
    }
    while (available < NEW_NAME_BURST && nextRefill <= time) {
      available += 1;
      nextRefill += NEW_NAME_INTERVAL_MS;
    }
    let slots = available;
    const batch = ready.filter((name) => !newNames.has(name) || slots-- > 0);
    return { batch, delay: nextRefill - time };
  };
}

function cargoIndexTimeout(output) {
  return CARGO_INDEX_TIMEOUT_RE.test(output);
}

function reportedUploads(output, version, crates) {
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

function readIndexEntry(crate, version, indexFile, runCurl, seconds, remaining) {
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
    String(Math.min(5, seconds)),
    "--max-time",
    String(seconds),
    url,
  ]);
  if (result.status === 28 && remaining() <= 0) return false;
  if (result.status !== 0) {
    const detail = (result.stderr || "").trim();
    throw new Error(
      `Could not read the crates.io index for ${crate} at ${url}${detail ? `: ${detail}` : ""}`,
    );
  }
  const status = result.stdout.trim();
  if (status === "200") return indexHasVersion(readFileSync(indexFile, "utf8"), version);
  if (status === "404") return null;
  throw new Error(`crates.io index lookup for ${crate} returned HTTP ${status}`);
}

function scanIndex(
  crates,
  version,
  indexFile,
  runCurl,
  { indexed, newNames },
  remaining,
  stopAt = 0,
) {
  const budgetLeft = () => remaining() - stopAt;
  for (const crate of crates) {
    if (indexed.has(crate)) continue;
    const milliseconds = Math.floor(budgetLeft());
    if (milliseconds <= 0) break;
    const found = readIndexEntry(
      crate,
      version,
      indexFile,
      runCurl,
      Math.min(30, milliseconds / 1000),
      budgetLeft,
    );
    if (found === null) newNames.add(crate);
    if (found) {
      console.log(`${crate} ${version} is already in the crates.io index; skipping`);
      indexed.add(crate);
    }
  }
}

function scanRound(
  crates,
  acceptedUploads,
  publishAttempts,
  version,
  indexFile,
  runCurl,
  index,
  remaining,
) {
  if (!acceptedUploads.length) {
    scanIndex(crates, version, indexFile, runCurl, index, remaining);
    return;
  }
  scanIndex(acceptedUploads, version, indexFile, runCurl, index, remaining);
  if (publishAttempts === 0) return;

  const accepted = new Set(acceptedUploads);
  const others = crates.filter((crate) => !accepted.has(crate));
  const missing = () => acceptedUploads.filter((crate) => !index.indexed.has(crate));
  if (!missing().length) {
    scanIndex(others, version, indexFile, runCurl, index, remaining);
    return;
  }
  // Keep the final lookup reserve intact while any accepted upload is still unindexed.
  const aboveReserveBeforeOthers = remaining() > FINAL_LOOKUP_MS;
  scanIndex(others, version, indexFile, runCurl, index, remaining, FINAL_LOOKUP_MS);
  if (aboveReserveBeforeOthers && remaining() <= FINAL_LOOKUP_MS) {
    scanIndex(missing(), version, indexFile, runCurl, index, remaining);
    if (!missing().length) {
      scanIndex(others, version, indexFile, runCurl, index, remaining);
    }
  }
}

function publishCargo(
  version,
  {
    runCargo = cargo,
    runCurl = curl,
    tempRoot = os.tmpdir(),
    writeOutput = writeCargoOutput,
    sleep = sleepSync,
    wallNow = Date.now,
    now = () => Math.floor(performance.now()),
  } = {},
) {
  const metadata = runCargo(["metadata", "--locked", "--no-deps", "--format-version", "1"]);
  if (metadata.status !== 0) throw new Error(cargoFailure("metadata", metadata));
  const workspace = JSON.parse(metadata.stdout);
  const crates = publishableCrates(workspace);
  const dependencies = new Map(
    workspace.packages.map(({ name, dependencies = [] }) => [
      name,
      // Cargo reports "*" for path-only dev dependencies and drops them when packaging.
      dependencies
        .filter((dep) => dep.path && (dep.kind !== "dev" || (dep.req && dep.req !== "*")))
        .map((dep) => dep.name),
    ]),
  );
  if (crates.length === 0)
    throw new Error("No crates.io-publishable Cargo workspace packages found");

  const tempDirectory = mkdtempSync(path.join(tempRoot, "crates-index-"));
  try {
    const indexFile = path.join(tempDirectory, "index");
    let acceptedUploads = [];
    const index = { indexed: new Set(), newNames: new Set() };
    const { indexed, newNames } = index;
    const pace = newNamePacer(newNames, indexed, now);
    let deadline = Infinity;
    let waitLeft = MAX_RATE_WAIT_MS;
    function waitForRateLimit(delay) {
      if (delay > waitLeft)
        throw new Error(
          "Cargo rate wait exceeds the 40-minute budget. Resume the same version later.",
        );
      waitLeft -= delay;
      console.log(`Waiting ${delay}ms for crates.io publish capacity`);
      sleep(delay);
      // Rate waits must not consume the five-minute post-upload indexing window.
      deadline = now() + INDEX_POLL_WAIT_BUDGET_MS;
    }
    let publishAttempts = 0;
    let timeoutStatus = 1;
    let waitRound = 0;
    const remaining = () => deadline - now();
    while (publishAttempts < MAX_PUBLISH_ATTEMPTS) {
      // A successful batch is known in full. After a timeout or 429 Cargo may have uploaded more than it logged;
      // check accepted uploads first and keep the final lookup reserve for them while any remain unindexed.
      scanRound(
        crates,
        acceptedUploads,
        publishAttempts,
        version,
        indexFile,
        runCurl,
        index,
        remaining,
      );
      if (deadline === Infinity && newNames.size)
        console.log(`Found ${newNames.size} new Cargo crate name(s)`);
      const excluded = crates.filter((crate) => indexed.has(crate));
      const pending = crates.filter((crate) => !indexed.has(crate));
      const missingAccepted = acceptedUploads.filter((crate) => pending.includes(crate));
      const budget = remaining();
      if (
        (budget <= 0 && pending.length) ||
        (missingAccepted.length && budget <= FINAL_LOOKUP_MS)
      ) {
        console.log(
          `Index wait expired; pending: ${pending.join(" ")}; missing accepted uploads: ${missingAccepted.join(" ")}; stopping to avoid duplicate uploads`,
        );
        return { exitCode: timeoutStatus, pending, excluded };
      }
      if (missingAccepted.length) {
        const delay = Math.min(
          INDEX_POLL_DELAYS_MS[Math.min(waitRound, INDEX_POLL_DELAYS_MS.length - 1)],
          budget - FINAL_LOOKUP_MS,
        );
        waitRound += 1;
        console.log(
          `Waiting ${delay}ms for crates.io to index accepted upload(s): ${missingAccepted.join(" ")}`,
        );
        sleep(delay);
        continue;
      }
      waitRound = 0;
      acceptedUploads = [];

      if (pending.length === 0) {
        console.log(`Every publishable Cargo crate already has ${version} in the crates.io index`);
        return { exitCode: 0, pending, excluded };
      }

      const eligible = pending.filter(
        (crate) => !dependencies.get(crate).some((dep) => pending.includes(dep)),
      );
      if (!eligible.length) throw new Error(`Circular Cargo dependencies: ${pending.join(" ")}`);
      const { batch: ready, delay } = pace(eligible);
      if (!ready.length) {
        waitForRateLimit(delay);
        continue;
      }
      publishAttempts += 1;
      console.log(`Publishing ${ready.length} Cargo crate(s) at ${version}: ${ready.join(" ")}`);
      const args = ["publish", "--locked", "--workspace", "--no-verify"];
      for (const crate of crates) if (!ready.includes(crate)) args.push("--exclude", crate);
      const publish = runCargo(args);
      deadline = now() + INDEX_POLL_WAIT_BUDGET_MS;
      writeOutput(publish);
      if (publish.status === 0) {
        if (ready.length === pending.length) return { exitCode: 0, pending, excluded };
        acceptedUploads = ready;
        publishAttempts = 0;
        timeoutStatus = 1;
        continue;
      }
      const output = `${publish.stdout ?? ""}\n${publish.stderr ?? ""}`;
      const retry = retryDelay(
        output,
        wallNow,
        newNames.size ? NEW_NAME_INTERVAL_MS : UPDATE_INTERVAL_MS,
      );
      if (retry !== null && publishAttempts < MAX_PUBLISH_ATTEMPTS) {
        acceptedUploads = reportedUploads(output, version, ready);
        timeoutStatus = publish.status ?? 1;
        waitForRateLimit(retry);
        // Rescan the whole pending set, even when Cargo reported no uploads.
        continue;
      }
      if (!cargoIndexTimeout(output) || publishAttempts === MAX_PUBLISH_ATTEMPTS) {
        return { exitCode: publish.status ?? 1, pending, excluded };
      }
      acceptedUploads = reportedUploads(output, version, crates);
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
