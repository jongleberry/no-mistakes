"use strict";

const { posix, win32 } = require("node:path");
const { fileURLToPath, pathToFileURL } = require("node:url");

const TEMP_PREFIXES = /^\/(?:var\/)?tmp(?:\/|$)/;

function isDrivePath(path) {
  return /^[A-Za-z]:[/\\]/.test(path);
}

function isAbsolute(path) {
  return posix.isAbsolute(path) || isDrivePath(path);
}

function pathSeparators(path, base) {
  return isDrivePath(base) || isDrivePath(path) ? path.replaceAll("\\", "/") : path;
}

function isAbsoluteOperand(value) {
  if (typeof value === "string") return isAbsolute(value);
  return (
    value?.kind === "anchor" ||
    (value?.kind === "repo" && (value.absolute || isAbsolute(value.normalized)))
  );
}

function pathOperands(args, resolving, resolveOperand) {
  if (!resolving) return args.map(resolveOperand);
  const suffix = [];
  for (let index = args.length - 1; index >= 0; index--) {
    const operand = resolveOperand(args[index]);
    suffix.push(operand);
    if (isAbsoluteOperand(operand)) break;
  }
  return suffix.reverse();
}

function hasDirectorySeparator(path, base) {
  return pathSeparators(path, base).includes("/");
}

function normalizePath(path) {
  return isDrivePath(path) ? win32.normalize(path).replaceAll("\\", "/") : posix.normalize(path);
}

function absolutePath(base, path) {
  const value = pathSeparators(path, base);
  return normalizePath(isAbsolute(value) ? value : `${base}/${value}`);
}

function normalizePathResult(anchor, rawSegments, fixtureDirs, anchors) {
  const joined = pathSeparators(rawSegments.join("/"), anchors[anchor]);
  if (anchor === "cwd" && TEMP_PREFIXES.test(joined)) return { kind: "temp" };
  const normalized = normalizePath(joined);
  const segments = normalized.split("/").filter((s) => s && s !== ".");
  if (segments.some((segment) => fixtureDirs.has(segment))) return { kind: "fixture" };
  return { kind: "repo", anchor, key: absolutePath(anchors[anchor], normalized), normalized };
}

function markAbsolute(resolved, absolute) {
  return absolute && resolved.kind === "repo" ? { ...resolved, absolute: true } : resolved;
}

function directoryName(path, base) {
  const style = isDrivePath(base) || isDrivePath(path) ? win32 : posix;
  return pathSeparators(style.dirname(path), base);
}

function parentOperand(target, base) {
  if (!target.absolute || isAbsolute(target.normalized)) {
    return directoryName(target.normalized, base);
  }
  const style = isDrivePath(target.key) ? win32 : posix;
  return style.relative(base, style.dirname(target.key));
}

function relativeFileUrl(input, filename) {
  const windows = isDrivePath(filename);
  const path = windows ? win32 : posix;
  try {
    const url = new URL(input, pathToFileURL(filename, { windows }));
    return path.relative(path.dirname(filename), fileURLToPath(url, { windows }));
  } catch {
    return null;
  }
}

module.exports = {
  absolutePath,
  directoryName,
  hasDirectorySeparator,
  isAbsolute,
  isAbsoluteOperand,
  markAbsolute,
  normalizePathResult,
  parentOperand,
  pathOperands,
  relativeFileUrl,
};
