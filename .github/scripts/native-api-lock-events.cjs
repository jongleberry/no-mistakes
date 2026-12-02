"use strict";

const fs = require("node:fs");
const path = require("node:path");

function normalizePath(value) {
  return typeof value === "string" ? value.replaceAll("\\", "/") : "";
}

function readLockEvents(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return [];
  const raw = fs.readFileSync(filePath, "utf8").trim();
  if (!raw) return [];
  return raw
    .split("\n")
    .filter((line) => line.trim().length > 0)
    .map((line, index) => {
      try {
        return JSON.parse(line);
      } catch (error) {
        throw new Error(`invalid lock event JSON at line ${index + 1}: ${error.message}`);
      }
    });
}

function finiteNumber(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function analyzeLockEvents(events) {
  if (!Array.isArray(events) || events.length === 0) return [];
  const byLock = new Map();
  for (const event of events) {
    if (
      !event ||
      typeof event.request !== "string" ||
      !finiteNumber(event.startedAtMs) ||
      !finiteNumber(event.endedAtMs)
    ) {
      continue;
    }
    const lockKey = typeof event.lockKey === "string" && event.lockKey ? event.lockKey : "default";
    if (!byLock.has(lockKey)) byLock.set(lockKey, []);
    byLock.get(lockKey).push({ ...event, lockKey });
  }

  const analyzed = [];
  for (const group of byLock.values()) {
    group.sort((a, b) => a.endedAtMs - b.endedAtMs || a.startedAtMs - b.startedAtMs);
    const completed = [];
    let prevEndedAtMs = -Infinity;
    for (const event of group) {
      const durationMeasured = finiteNumber(event.acquiredAtMs) || finiteNumber(event.heldMs);
      const acquiredAtMs = finiteNumber(event.acquiredAtMs)
        ? event.acquiredAtMs
        : Math.max(event.startedAtMs, prevEndedAtMs);
      const waitMs = finiteNumber(event.waitMs)
        ? Math.max(0, event.waitMs)
        : Math.max(0, acquiredAtMs - event.startedAtMs);
      const heldMs = finiteNumber(event.heldMs)
        ? Math.max(0, event.heldMs)
        : Math.max(0, event.endedAtMs - acquiredAtMs);

      let blockedBy;
      if (Array.isArray(event.blockedBy)) {
        blockedBy = event.blockedBy
          .filter((holder) => holder && typeof holder.request === "string")
          .map((holder) => ({
            request: holder.request,
            test: holder.test ?? null,
            file: holder.file ?? null,
            heldMs: finiteNumber(holder.heldMs) ? holder.heldMs : 0,
            estimated:
              typeof holder.estimated === "boolean"
                ? holder.estimated
                : !finiteNumber(holder.heldMs),
            overlapMs: finiteNumber(holder.overlapMs)
              ? holder.overlapMs
              : finiteNumber(holder.heldMs)
                ? holder.heldMs
                : 0,
          }));
      } else {
        blockedBy = [];
        for (const holder of completed) {
          if (holder.endedAtMs <= event.startedAtMs || holder.acquiredAtMs >= acquiredAtMs) {
            continue;
          }
          const overlapMs =
            Math.min(holder.endedAtMs, acquiredAtMs) -
            Math.max(event.startedAtMs, holder.acquiredAtMs);
          if (overlapMs <= 0) continue;
          blockedBy.push({
            request: holder.request,
            test: holder.test ?? null,
            file: holder.file ?? null,
            heldMs: holder.heldMs,
            estimated: holder.estimated,
            overlapMs,
          });
        }
      }
      blockedBy.sort(
        (a, b) =>
          b.overlapMs - a.overlapMs || b.heldMs - a.heldMs || a.request.localeCompare(b.request),
      );
      const record = {
        ...event,
        acquiredAtMs,
        waitMs,
        heldMs,
        estimated: !durationMeasured,
        blockedBy,
      };
      completed.push(record);
      analyzed.push(record);
      if (event.endedAtMs > prevEndedAtMs) prevEndedAtMs = event.endedAtMs;
    }
  }
  return analyzed;
}

function sameTestFile(eventFile, rowFile) {
  if (!eventFile || !rowFile) return true;
  const a = normalizePath(eventFile);
  const b = normalizePath(rowFile);
  return a === b || a.endsWith(`/${b}`) || b.endsWith(`/${a}`);
}

function normalizeTestName(name) {
  return typeof name === "string" ? name.replaceAll(" > ", " ").trim() : "";
}

function testMatches(event, row) {
  const eventName = normalizeTestName(event.test);
  const rowName = normalizeTestName(row.name);
  if (!eventName || eventName !== rowName) return false;
  return sameTestFile(event.file, row.file);
}

function attributeSlowTests(slowPassed, analyzedEvents) {
  if (!Array.isArray(slowPassed) || slowPassed.length === 0 || analyzedEvents.length === 0) {
    return [];
  }
  const attributions = [];
  for (const row of slowPassed) {
    const matching = analyzedEvents.filter((event) => testMatches(event, row));
    if (matching.length === 0) continue;
    const totalWaitMs = matching.reduce((sum, event) => sum + event.waitMs, 0);
    const totalHeldMs = matching.reduce((sum, event) => sum + event.heldMs, 0);
    const holderMap = new Map();
    for (const event of matching) {
      for (const holder of event.blockedBy) {
        const key = `${holder.request}\0${holder.test ?? ""}\0${holder.file ?? ""}`;
        const existing = holderMap.get(key);
        if (!existing || holder.heldMs > existing.heldMs) {
          holderMap.set(key, { ...holder });
        }
      }
    }
    const blockedBy = [...holderMap.values()].sort(
      (a, b) =>
        b.overlapMs - a.overlapMs || b.heldMs - a.heldMs || a.request.localeCompare(b.request),
    );
    const ownRequests = [...matching]
      .sort((a, b) => b.heldMs - a.heldMs || a.request.localeCompare(b.request))
      .slice(0, 3)
      .map((event) => ({
        request: event.request,
        heldMs: event.heldMs,
        waitMs: event.waitMs,
        estimated: event.estimated,
      }));
    attributions.push({
      file: row.file,
      name: row.name,
      durationMs: row.durationMs,
      totalWaitMs,
      totalHeldMs,
      blockedBy,
      ownRequests,
    });
  }
  return attributions;
}

function formatHolder(holder) {
  const location = holder.test ? ` (test: ${holder.test})` : "";
  if (holder.estimated) {
    return `${holder.request}${location} call duration ${holder.heldMs.toFixed(1)} ms (may include queue/lock wait)`;
  }
  return `${holder.request}${location} held lock for ${holder.heldMs.toFixed(1)} ms`;
}

function defaultLockEventsPath(reportPath) {
  return path.join(path.dirname(reportPath), "native-api-lock-events.jsonl");
}

module.exports = {
  readLockEvents,
  analyzeLockEvents,
  attributeSlowTests,
  formatHolder,
  defaultLockEventsPath,
};
