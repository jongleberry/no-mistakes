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
import projects from "./outside-projects.json" with { type: "json" };

// Leave 90 seconds of the six-minute step for reporting and cleanup.
const budget = 270000;
const remaining = (deadline) => Math.floor(deadline - performance.now());

export function download(url, path, timeout = 40000) {
  const result = spawnSync(
    "curl",
    ["-fsSL", "--max-time", String(timeout / 1000), "-o", path, url],
    {
      timeout,
      killSignal: "SIGKILL",
    },
  );
  if (result.error?.code === "ETIMEDOUT" || result.status === 28)
    throw new Error("download timeout");
  if (result.status !== 0) throw new Error(result.stderr?.toString() || String(result.error));
}

function release(dir, fetchFile, output) {
  const metadata = join(dir, "release.json");
  fetchFile("https://api.github.com/repos/jongleberry/no-mistakes/releases/latest", metadata);
  const { tag_name, assets } = JSON.parse(readFileSync(metadata, "utf8"));
  const asset = assets.find((a) => a.name === `no-mistakes-${tag_name}-x86_64-unknown-linux-gnu`);
  if (!asset) throw new Error(`missing Linux CLI for ${tag_name}`);
  const path = join(dir, "published");
  fetchFile(asset.browser_download_url, path);
  if ("sha256:" + createHash("sha256").update(readFileSync(path)).digest("hex") !== asset.digest) {
    throw new Error("release checksum mismatch");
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

// Compare top-level collections as multisets. Preserve duplicate rows and nested order.
function rows(report) {
  const stringify = (value) =>
    JSON.stringify(value, (_, item) =>
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b)))
        : item,
    );
  if (Array.isArray(report)) return report.map(stringify);
  return Object.entries(report).flatMap(([key, value]) =>
    Array.isArray(value)
      ? value.map((row) => key + ": " + stringify(row))
      : [key + "=" + stringify(value)],
  );
}

function difference(left, right) {
  const counts = new Map();
  for (const row of right) counts.set(row, (counts.get(row) ?? 0) + 1);
  return left.filter((row) => {
    if (!counts.get(row)) return true;
    counts.set(row, counts.get(row) - 1);
    return false;
  });
}

export function compare(base, head) {
  if (head.failure)
    return [base.failure === head.failure ? "known failure" : "problem", head.failure];
  if (base.failure) return ["changed", "published failed: " + base.failure];
  const before = rows(base.report);
  const after = rows(head.report);
  const added = difference(after, before);
  const removed = difference(before, after);
  if (!added.length && !removed.length && base.status === head.status) {
    const shape = (report) =>
      Array.isArray(report) ? "array" : JSON.stringify(Object.keys(report).sort());
    return shape(base.report) === shape(head.report)
      ? ["same", ""]
      : ["changed", "+0 −0 report fields changed"];
  }
  const samples = (list, sign) => list.slice(0, 2).map((row) => sign + row.slice(0, 140));
  return [
    "changed",
    [
      `+${added.length} −${removed.length}`,
      ...(base.status === head.status ? [] : [`exit ${base.status} → ${head.status}`]),
      ...samples(added, "+"),
      ...samples(removed, "−"),
    ].join(" "),
  ];
}

export function render(results) {
  const escape = (text) =>
    text
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll("|", "&#124;")
      .replaceAll("`", "&#96;")
      .replace(/\s+/g, " ");
  const order = [
    "problem",
    "unavailable",
    "known failure",
    "changed",
    "same",
    "completed",
    "not run",
  ];
  const lines = ["| Result | Project | Repeat | Detail |", "|---|---|---|---|"];
  for (const [state, reason, repo, command] of results.toSorted(
    (a, b) => order.indexOf(a[0]) - order.indexOf(b[0]),
  )) {
    const detail = escape(reason.slice(0, 750));
    if (state === "problem" || state === "unavailable") {
      console.log(`::warning::${repo} ${command} — ${detail.replaceAll("%", "%25")}`);
    }
    lines.push(
      `| ${state} | ${repo} | \`${command}\` | ${detail ? "<code>" + detail + "</code>" : ""} |`,
    );
  }
  return lines.join("\n") + "\n";
}

const repeat = (command) => `no-mistakes ${command} --root . --format json`;

function skipped({ repo, commands }, reason) {
  return commands.map((command) => ["not run", reason, repo, repeat(command)]);
}

function record(results, repo, command, base, head) {
  if (![base, head].some((result) => result.skipped || result.failure === "timeout")) {
    results.push([...compare(base, head), repo, repeat(command)]);
    return;
  }
  // A comparison would hide a shared timeout or imply that both versions ran.
  for (const [version, result] of [
    ["published", base],
    ["main", head],
  ]) {
    const state = result.skipped ? "not run" : result.failure ? "problem" : "completed";
    const detail = result.skipped ?? result.failure ?? "no comparison";
    results.push([state, version + ": " + detail, repo, repeat(command)]);
  }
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
