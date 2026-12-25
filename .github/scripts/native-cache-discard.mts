import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const TAR_BASENAMES = new Set(["tar", "gtar", "tar.exe"]);
const UUID_RE = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
const UUID_DIR_RE = new RegExp(`^${UUID_RE}$`, "i");
const CACHE_ARCHIVE_RE = /^cache\.t[a-z0-9.]+$/i;
const LIST_TIMEOUT_MS = 15_000;
// Leaves room for multiple LIST_TIMEOUT_MS attempts while staying well under the 2-minute step cap.
const STOP_TIMEOUT_MS = 45_000;
const POLL_INTERVAL_MS = 50;

function normalizePath(value) {
  return String(value).replace(/\\/g, "/").replace(/\/+$/, "");
}

function escapeRegex(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function extractExecutable(commandLine) {
  if (commandLine.startsWith('"')) {
    const end = commandLine.indexOf('"', 1);
    if (end <= 1) return { exe: "", rest: "" };
    return { exe: commandLine.slice(1, end), rest: commandLine.slice(end + 1) };
  }
  const match = commandLine.match(/^(\S+)([\s\S]*)$/);
  return match ? { exe: match[1], rest: match[2] } : { exe: "", rest: "" };
}

function flagArgPattern(flag, valuePattern) {
  return new RegExp(`(?:^|\\s)${flag}\\s+(?:"${valuePattern}"|${valuePattern})(?:\\s|$)`, "i");
}

function isNativeCacheExtractor(commandLine, workspace, runnerTemp) {
  if (typeof commandLine !== "string" || !workspace || !runnerTemp) return false;
  const normalized = commandLine.trim().replace(/\\/g, "/");
  const { exe, rest } = extractExecutable(normalized);
  if (!exe || !TAR_BASENAMES.has(path.posix.basename(exe).toLowerCase())) return false;
  const normTemp = normalizePath(runnerTemp);
  const normWorkspace = normalizePath(workspace);
  if (!normTemp || !normWorkspace) return false;
  const archiveRe = flagArgPattern(
    "-x(?:f|\\s+-f)",
    `${escapeRegex(normTemp)}/${UUID_RE}/cache\\.t[a-z0-9.]+`,
  );
  const dirRe = flagArgPattern("-C", escapeRegex(normWorkspace));
  return archiveRe.test(rest) && dirRe.test(rest);
}

function parseUnixProcesses(stdout) {
  const entries = [];
  for (const line of String(stdout || "").split("\n")) {
    const match = line.match(/^\s*([1-9]\d*)\s+(.+)$/);
    if (match) entries.push({ pid: Number(match[1]), commandLine: match[2] });
  }
  return entries;
}

function parseWindowsProcesses(stdout) {
  const text = String(stdout || "").trim();
  if (!text) return [];
  const parsed = JSON.parse(text);
  const rows = Array.isArray(parsed) ? parsed : [parsed];
  return rows
    .filter((row) => row && Number.isInteger(row.ProcessId) && typeof row.CommandLine === "string")
    .map((row) => ({ pid: row.ProcessId, commandLine: row.CommandLine }));
}

function listProcesses(options = {}) {
  const platform = options.platform ?? process.platform;
  const run = options.spawnSync ?? spawnSync;
  const spawnOptions = { encoding: "utf8", timeout: LIST_TIMEOUT_MS, maxBuffer: 16 * 1024 * 1024 };
  if (platform === "win32") {
    const result = run(
      "powershell",
      [
        "-NoProfile",
        "-Command",
        "Get-CimInstance Win32_Process | Select-Object ProcessId,CommandLine | ConvertTo-Json -Compress",
      ],
      spawnOptions,
    );
    if (result.error || result.status !== 0) {
      throw new Error(
        `Unable to inspect Windows processes before cache cleanup: ${result.error?.message || result.stderr || result.status}`,
      );
    }
    return parseWindowsProcesses(result.stdout);
  }
  const result = run("ps", ["-eww", "-o", "pid=,args="], spawnOptions);
  if (result.error || result.status !== 0) {
    throw new Error(
      `Unable to inspect Unix processes before cache cleanup: ${result.error?.message || result.stderr || result.status}`,
    );
  }
  return parseUnixProcesses(result.stdout);
}

function findExtractors(workspace, runnerTemp, options = {}) {
  const selfPid = options.selfPid ?? process.pid;
  return listProcesses(options)
    .filter(
      ({ pid, commandLine }) =>
        pid !== selfPid && isNativeCacheExtractor(commandLine, workspace, runnerTemp),
    )
    .map(({ pid }) => pid);
}

function terminateProcess(pid, options = {}) {
  const platform = options.platform ?? process.platform;
  const run = options.spawnSync ?? spawnSync;
  const kill = options.kill ?? process.kill;
  if (platform === "win32") {
    run("taskkill", ["/PID", String(pid), "/T", "/F"], { encoding: "utf8", timeout: 10_000 });
    return;
  }
  try {
    kill(pid, "SIGKILL");
  } catch (error) {
    if (error.code !== "ESRCH") throw error;
  }
}

async function scanExtractorsWithRetry(workspace, runnerTemp, deadline, options) {
  const now = options.now ?? (() => performance.now());
  const wait = options.delay ?? delay;
  const pollMs = options.pollMs ?? POLL_INTERVAL_MS;
  while (true) {
    try {
      return findExtractors(workspace, runnerTemp, options);
    } catch (error) {
      if (now() >= deadline) throw error;
      await wait(pollMs);
    }
  }
}

async function stopExtractors(workspace, runnerTemp, options = {}) {
  const now = options.now ?? (() => performance.now());
  const wait = options.delay ?? delay;
  const log = options.log ?? console.log;
  const timeoutMs = options.timeoutMs ?? STOP_TIMEOUT_MS;
  const pollMs = options.pollMs ?? POLL_INTERVAL_MS;
  const deadline = now() + timeoutMs;
  const signalled = await scanExtractorsWithRetry(workspace, runnerTemp, deadline, options);
  for (const pid of signalled) terminateProcess(pid, options);

  let active = signalled;
  while (active.length > 0) {
    const running = new Set(await scanExtractorsWithRetry(workspace, runnerTemp, deadline, options));
    active = active.filter((pid) => running.has(pid));
    if (active.length === 0) break;
    if (now() >= deadline)
      throw new Error(`Native cache extractors still running: ${active.join(", ")}`);
    await wait(pollMs);
  }
  for (const pid of signalled)
    log(`Stopped unfinished native cache extraction (PID ${pid})`);
  return signalled;
}

function findAbandonedArchives(runnerTemp, options = {}) {
  const exists = options.existsSync ?? fs.existsSync;
  const readdir = options.readdirSync ?? fs.readdirSync;
  if (!exists(runnerTemp)) return [];
  const found = [];
  for (const entry of readdir(runnerTemp, { withFileTypes: true })) {
    if (!entry.isDirectory() || !UUID_DIR_RE.test(entry.name)) continue;
    const dir = path.join(runnerTemp, entry.name);
    const files = readdir(dir, { withFileTypes: true });
    const archives = files.filter((file) => file.isFile() && CACHE_ARCHIVE_RE.test(file.name));
    if (archives.length === 0) continue;
    found.push({ dir, archives, removeDir: files.length === archives.length });
  }
  return found;
}

function removeAbandonedArchives(runnerTemp, options = {}) {
  const remove = options.rmSync ?? fs.rmSync;
  for (const { dir, archives, removeDir } of findAbandonedArchives(runnerTemp, options)) {
    for (const archive of archives) {
      remove(path.join(dir, archive.name), { force: true, maxRetries: 5, retryDelay: 200 });
    }
    if (removeDir) {
      remove(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    }
  }
}

async function discard(env = process.env, options = {}) {
  const {
    GITHUB_WORKSPACE: workspace,
    RUNNER_TEMP: runnerTemp,
    CACHE_RESTORE_OUTCOME: restoreOutcome,
  } = env;
  if (!workspace || !runnerTemp)
    throw new Error("Expected GITHUB_WORKSPACE and RUNNER_TEMP for native cache cleanup");
  if (restoreOutcome !== "success" || findAbandonedArchives(runnerTemp, options).length > 0) {
    await stopExtractors(workspace, runnerTemp, options);
  }
  const remove = options.rmSync ?? fs.rmSync;
  for (const targetPath of [
    path.join(workspace, "target", "debug"),
    path.join(workspace, "target", ".rustc_info.json"),
    path.join(runnerTemp, options.inputs ?? "nm-cargo-inputs"),
  ]) {
    remove(targetPath, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
  removeAbandonedArchives(runnerTemp, options);
}

if (import.meta.main) {
  discard().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}

export {
  discard,
  isNativeCacheExtractor,
  listProcesses,
  parseUnixProcesses,
  parseWindowsProcesses,
  removeAbandonedArchives,
  stopExtractors,
};
