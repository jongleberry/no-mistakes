"use strict";

const { posix, win32 } = require("node:path");
const { fileURLToPath, pathToFileURL } = require("node:url");

const TEMP_PREFIXES = /^\/(?:var\/)?tmp(?:\/|$)/;

function isAbsolute(path) {
  return posix.isAbsolute(path) || /^[A-Za-z]:[/\\]/.test(path);
}

function absolutePath(base, path) {
  const value = path.replace(/\\/g, "/");
  return isAbsolute(value) ? posix.normalize(value) : posix.join(base, value);
}

function normalizePathResult(anchor, rawSegments, fixtureDirs, anchors) {
  const joined = rawSegments.join("/").replace(/\\/g, "/");
  if (anchor === "cwd" && TEMP_PREFIXES.test(joined)) return { kind: "temp" };
  const normalized = posix.normalize(joined);
  const segments = normalized.split("/").filter((s) => s && s !== ".");
  if (segments.some((segment) => fixtureDirs.has(segment))) return { kind: "fixture" };
  return { kind: "repo", anchor, key: absolutePath(anchors[anchor], normalized), normalized };
}

function markAbsolute(resolved, absolute) {
  return absolute && resolved.kind === "repo" ? { ...resolved, absolute: true } : resolved;
}

function relativeFileUrl(input, filename) {
  const windows = /^[A-Za-z]:[/\\]/.test(filename);
  const path = windows ? win32 : posix;
  try {
    const url = new URL(input, pathToFileURL(filename, { windows }));
    return path.relative(path.dirname(filename), fileURLToPath(url, { windows }));
  } catch {
    return null;
  }
}

module.exports = { absolutePath, isAbsolute, markAbsolute, normalizePathResult, relativeFileUrl };
