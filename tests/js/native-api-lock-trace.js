"use strict";

const fs = require("node:fs");
const path = require("node:path");

// Keep in sync with `pure`/`independent` `json_binding!` variants in `crates/no-mistakes-napi/src/binding_macro.rs` and `primitive_bindings.rs`.
const LOCK_FREE_METHODS = new Set([
  "version",
  "lockStatusJson",
  "listSkillsJson",
  "getSkillJson",
  "diagnosticsSnapshotJson",
  "renameNoReplace",
  "acquirePlanningArtifactLock",
  "releasePlanningArtifactLock",
  "parsePostgresSqlJson",
  "postgresTableInventoryJson",
  "extractExecutedPostgresSqlJson",
  "postgresIdempotentInsertJson",
  "postgresRequireMatchesJson",
]);

function relativeDisplay(value, cwd) {
  if (typeof value !== "string" || !value) return null;
  const rel = path.relative(cwd, value).replaceAll("\\", "/");
  return rel && !rel.startsWith("..") ? rel : value.replaceAll("\\", "/");
}

function describeRequest(methodName, input, cwd = process.cwd()) {
  let raw = "";
  if (Buffer.isBuffer(input)) raw = input.toString("utf8");
  else if (typeof input === "string") raw = input;
  if (!raw) return methodName;
  try {
    const parsed = JSON.parse(raw);
    const parts = [];
    const root = relativeDisplay(parsed?.root, cwd);
    if (root) parts.push(root);
    const config = relativeDisplay(parsed?.config, cwd);
    if (config && config !== root) {
      parts.push(root && config.startsWith(`${root}/`) ? config.slice(root.length + 1) : config);
    }
    if (parts.length > 0) return `${methodName} (${parts.join(", ")})`;
  } catch {
    // Non-JSON or synthetic input falls back to the method name.
  }
  return methodName;
}

function currentTestMetadata() {
  try {
    const state = globalThis.expect?.getState?.();
    return {
      test: typeof state?.currentTestName === "string" ? state.currentTestName : null,
      file: typeof state?.testPath === "string" ? state.testPath : null,
    };
  } catch {
    return { test: null, file: null };
  }
}

function installNativeApiLockTrace({
  addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH,
  logPath = process.env.NO_MISTAKES_NATIVE_API_LOCK_LOG,
  env = process.env,
  cwd = process.cwd(),
} = {}) {
  if (!logPath || !addonPath) return false;
  let addon;
  try {
    addon = require(addonPath);
  } catch {
    return false;
  }
  if (!addon || typeof addon !== "object" || addon.__noMistakesLockTraceInstalled) {
    return false;
  }
  const lockKey = env.XDG_RUNTIME_DIR || `pid:${process.pid}`;
  fs.mkdirSync(path.dirname(logPath), { recursive: true });
  let startedCalls = 0;
  let pendingCalls = 0;
  for (const [methodName, original] of Object.entries(addon)) {
    if (typeof original !== "function" || LOCK_FREE_METHODS.has(methodName)) continue;
    addon[methodName] = function wrappedNativeCall(...args) {
      const startedAtMs = Date.now();
      const { test, file } = currentTestMetadata();
      const request = describeRequest(methodName, args[0], cwd);
      const call = ++startedCalls;
      const isolated = pendingCalls++ === 0;
      const cpuStart = process.cpuUsage();
      const record = () => {
        const cpu = process.cpuUsage(cpuStart);
        // Process CPU includes libuv and Rayon workers. Overlapping calls share
        // this counter, so their CPU cannot be attributed to either call.
        const cpuMs = isolated && call === startedCalls ? (cpu.user + cpu.system) / 1_000 : null;
        pendingCalls -= 1;
        const endedAtMs = Date.now();
        const entry = {
          request,
          test,
          file,
          pid: process.pid,
          lockKey,
          startedAtMs,
          endedAtMs,
          durationMs: endedAtMs - startedAtMs,
          cpuMs,
        };
        try {
          fs.appendFileSync(logPath, `${JSON.stringify(entry)}\n`);
        } catch {
          // Diagnostic tracing must never fail a test invocation.
        }
      };
      try {
        const result = original.apply(this, args);
        if (result && typeof result.then === "function") {
          return result.finally(record);
        }
        record();
        return result;
      } catch (error) {
        record();
        throw error;
      }
    };
  }
  Object.defineProperty(addon, "__noMistakesLockTraceInstalled", { value: true });
  return true;
}

module.exports = { LOCK_FREE_METHODS, describeRequest, installNativeApiLockTrace };
