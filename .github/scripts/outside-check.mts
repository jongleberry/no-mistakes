import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  appendFileSync,
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { record, render, skipped } from "./outside-report.mts";
export { compare, render } from "./outside-report.mts";
import projects from "./outside-projects.json" with { type: "json" };

// Leave 90 seconds of the six-minute step for reporting and cleanup.
const budget = 270000;
const DOWNLOAD_RETRIES = 1;
const remaining = (deadline) => Math.floor(deadline - performance.now());

export function download(url, path, timeout = 40000, { retry = false, token = undefined } = {}) {
  // Pass the API header over stdin and reject redirects on authenticated requests.
  const auth = token ? ["--header", "@-", "--max-redirs", "0"] : [];
  const retries = retry ? ["--retry", String(DOWNLOAD_RETRIES), "--retry-connrefused"] : [];
  const result = spawnSync(
    "curl",
    ["-fsSL", ...auth, ...retries, "--max-time", String(timeout / 1000), "-o", path, url],
    {
      input: token ? `Authorization: Bearer ${token}\n` : undefined,
      timeout: retry ? timeout * (DOWNLOAD_RETRIES + 1) + 5000 : timeout,
      killSignal: "SIGKILL",
    },
  );
  if (result.error?.code === "ETIMEDOUT" || result.status === 28)
    throw new Error("download timeout");
  if (result.status !== 0) throw new Error(result.stderr?.toString() || String(result.error));
}

export function release(dir, fetchFile, output, fetchMetadata = fetchFile) {
  const metadata = join(dir, "release.json");
  fetchMetadata("https://api.github.com/repos/jongleberry/no-mistakes/releases/latest", metadata);
  const { tag_name, assets } = JSON.parse(readFileSync(metadata, "utf8"));
  const asset = assets.find((a) => a.name === `no-mistakes-${tag_name}-x86_64-unknown-linux-gnu`);
  if (!asset) throw new Error(`missing Linux CLI for ${tag_name}`);
  const path = join(dir, "published");
  const digests = [];
  for (let attempt = 0; ; attempt++) {
    fetchFile(asset.browser_download_url, path);
    const digest = "sha256:" + createHash("sha256").update(readFileSync(path)).digest("hex");
    if (digest === asset.digest) break;
    rmSync(path, { force: true });
    digests.push(digest);
    if (attempt >= DOWNLOAD_RETRIES) {
      throw new Error(
        `release checksum mismatch: expected ${asset.digest}, received ${digests.join(" then ")}`,
      );
    }
  }
  writeFileSync(join(output, "release.json"), JSON.stringify({ tag_name, digest: asset.digest }));
  chmodSync(path, 0o700);
  return path;
}

function checkout({ repo, sha, config }, dir, fetchFile, deadline) {
  if (!/^[\w.-]+\/[\w.-]+$/.test(repo) || !/^[a-f0-9]{40}$/.test(sha))
    throw new Error("invalid pin");
  const archive = join(dir, "project.tar.gz");
  fetchFile(`https://codeload.github.com/${repo}/tar.gz/${sha}`, archive);
  const timeout = Math.min(30000, remaining(deadline));
  if (timeout <= 0) return;
  const cwd = mkdtempSync(join(dir, "source-"));
  const result = spawnSync("tar", ["-xzf", archive, "--strip-components=1"], {
    cwd,
    timeout,
    killSignal: "SIGKILL",
  });
  if (result.error?.code === "ETIMEDOUT") throw new Error("unpack timeout");
  if (result.status !== 0) throw new Error(result.stderr?.toString() || "cannot unpack project");
  writeFileSync(join(cwd, ".no-mistakes.yml"), JSON.stringify(config), { flag: "wx" });
  return cwd;
}

export function parse({ status, error, signal, stdout, stderr }) {
  if (error?.code === "ETIMEDOUT") return { failure: "timeout" };
  if (error || signal) return { failure: error?.message ?? `crash (${signal})` };
  stderr = stderr.replace(/^waiting for lock held by pid .*$/gm, "").trim();
  if (status !== 0 && status !== 1)
    return { failure: `exit ${status}: ${stderr.trim() || stdout.trim()}` };
  try {
    const report = JSON.parse(stdout);
    if (
      report &&
      typeof report === "object" &&
      !report.error &&
      (Array.isArray(report) || Object.keys(report).length)
    )
      return { report, status };
    if (report?.error) return { failure: JSON.stringify(report.error) };
  } catch {
    // Keep the raw output in the artifact.
  }
  return { failure: `invalid JSON (exit ${status}) ${stderr.trim()}`.trim() };
}

function run(cli, command, cwd, file, timeout) {
  const result = spawnSync(cli, command.split(" "), {
    cwd,
    timeout,
    killSignal: "SIGKILL",
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    env: {
      PATH: "/nonexistent",
      HOME: dirname(cwd),
      XDG_RUNTIME_DIR: dirname(cwd),
      TMPDIR: dirname(cwd),
      RAYON_NUM_THREADS: "4",
    },
  });
  writeFileSync(file + ".json", result.stdout ?? "");
  writeFileSync(file + ".stderr", result.stderr ?? "");
  const parsed = parse(result);
  if (parsed.failure) parsed.failure = parsed.failure.replaceAll(cwd, ".");
  return parsed;
}

function audit(dir, candidate, baseline, output, manifest, fetchFile, deadline) {
  const results = [];
  for (const project of manifest) {
    const { repo, commands } = project;
    let cwd;
    try {
      cwd = remaining(deadline) > 0 && checkout(project, dir, fetchFile, deadline);
      if (!cwd) {
        results.push(...skipped(project, "overall deadline"));
        continue;
      }
    } catch (error) {
      results.push(["unavailable", error.message, repo, "project download or setup"]);
      results.push(...skipped(project, "project unavailable"));
      continue;
    }
    try {
      const reports = join(output, repo);
      mkdirSync(reports, { recursive: true });
      const times = [];
      const versions = [baseline, candidate].map((cli, i) => {
        const start = performance.now();
        const reportsForVersion = commands.map((command, index) => {
          const left = remaining(Math.min(deadline, start + 120000));
          if (left <= 0)
            return { skipped: remaining(deadline) <= 0 ? "overall deadline" : "project deadline" };
          return run(
            cli,
            command + " --root . --format json",
            cwd,
            join(reports, `${i ? "main" : "published"}-${index}`),
            Math.min(left, 30000),
          );
        });
        times.push(((performance.now() - start) / 1000).toFixed(2));
        return reportsForVersion;
      });
      console.log(`${repo} published/main seconds ${times.join("/")}`);
      commands.forEach((command, i) =>
        record(results, repo, command, versions[0][i], versions[1][i]),
      );
      rmSync(cwd, { recursive: true });
    } catch (error) {
      results.push(["unavailable", error.message, repo, "project audit"]);
    }
  }
  return results;
}

export function main([candidate, output, baseline], manifest = projects, fetchFile = download) {
  const deadline = performance.now() + budget;
  const fetchWithinBudget = (url, path) => {
    const timeout = Math.min(40000, remaining(deadline));
    if (timeout <= 0) throw new Error("overall deadline before download");
    fetchFile(url, path, timeout);
  };
  const dir = mkdtempSync(join(tmpdir(), "outside-"));
  try {
    mkdirSync(output, { recursive: true });
    writeFileSync(join(output, "projects.json"), JSON.stringify(manifest, null, 2));
    let published;
    try {
      published = baseline ? resolve(baseline) : release(dir, fetchWithinBudget, output);
    } catch (error) {
      writeSummary(output, [
        ["unavailable", error.message, "all", "release download"],
        ...manifest.flatMap((project) => skipped(project, "release unavailable")),
      ]);
      return;
    }
    writeSummary(
      output,
      audit(dir, resolve(candidate), published, output, manifest, fetchWithinBudget, deadline),
    );
  } finally {
    rmSync(dir, { recursive: true });
  }
}

function writeSummary(output, results) {
  const table = render(results);
  writeFileSync(join(output, "summary.md"), table);
  appendFileSync(process.env.GITHUB_STEP_SUMMARY ?? "/dev/stdout", table);
}

if (import.meta.main) main(process.argv.slice(2));
