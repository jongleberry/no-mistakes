"use strict";

const { posix, win32 } = require("node:path");
const { fileURLToPath, pathToFileURL } = require("node:url");

const TEMP_PREFIXES = /^\/(?:var\/)?tmp(?:\/|$)/;

function isDrivePath(path) {
  return /^[A-Za-z]:[/\\]/.test(path);
}

function isUncPath(path) {
  return /^[/\\]{2}[^/\\]+[/\\][^/\\]+(?:[/\\]|$)/.test(path);
}

function isWindowsBase(path) {
  return isDrivePath(path) || isUncPath(path);
}

function isAbsolute(path) {
  return posix.isAbsolute(path) || isDrivePath(path);
}

function pathSeparators(path, base) {
  return isWindowsBase(base) || isDrivePath(path) ? path.replaceAll("\\", "/") : path;
}

function isAbsoluteOperand(value, anchors) {
  return (
    value.kind === "anchor" ||
    value.absolute ||
    hasIndependentRoot(value.normalized, anchors[value.anchor])
  );
}

function operandPath(operand, anchors) {
  if (typeof operand === "string") return pathSeparators(operand, anchors.cwd);
  if (operand?.kind === "anchor") return anchors[operand.anchor];
  return (operand?.absolute ? operand.key : operand?.normalized) ?? "";
}

function windowsResolveBase(args, before, resolveOperand, anchors) {
  for (let index = before - 1; index >= 0; index--) {
    const operand = resolveOperand(args[index]);
    const path = operandPath(operand, anchors);
    if (!path && operand !== "") return null;
    const device = win32.parse(path).root;
    if (isUncPath(device)) return device;
    if (/^[A-Za-z]:/.test(device)) return `${device.slice(0, 2)}/`;
  }
  return anchors.cwd;
}

function resolveDriveRelative(args, resolveOperand, anchors, drive) {
  const paths = [];
  const sameDrive = (value) =>
    isDrivePath(value) && value.slice(0, 2).toLowerCase() === drive.toLowerCase();
  let hasKnownBase = sameDrive(anchors.cwd);
  for (let index = args.length - 1; index >= 0; index--) {
    const operand = resolveOperand(args[index]);
    const path = operandPath(operand, anchors);
    if (!path && operand !== "") return null;
    paths.push(path);
    if (sameDrive(path) || (win32.isAbsolute(path) && !isWindowsBase(path))) {
      hasKnownBase = true;
      break;
    }
  }
  return hasKnownBase
    ? pathSeparators(win32.resolve(anchors.cwd, ...paths.reverse()), anchors.cwd)
    : null;
}

function pathOperands(args, resolving, resolveOperand, anchors) {
  if (!resolving) return { operands: args.map(resolveOperand), inferredRoot: false };
  const suffix = [];
  let inferredRoot = false;
  for (let index = args.length - 1; index >= 0; index--) {
    const operand = resolveOperand(args[index]);
    const path = operandPath(operand, anchors);
    if (isWindowsBase(anchors.cwd) && /^[A-Za-z]:(?:[^/]|$)/.test(path)) {
      return {
        operands: [resolveDriveRelative(args, resolveOperand, anchors, path.slice(0, 2))],
        inferredRoot: true,
      };
    }
    if (!isAbsolute(path)) {
      suffix.push(operand);
      continue;
    }
    if (isWindowsBase(anchors.cwd) && !isWindowsBase(path)) {
      const base = windowsResolveBase(args, index, resolveOperand, anchors);
      suffix.push(base === null ? null : absolutePath(base, path));
      inferredRoot = true;
    } else {
      suffix.push(operand);
    }
    break;
  }
  return { operands: suffix.reverse(), inferredRoot };
}

function hasIndependentRoot(path, base) {
  return isWindowsBase(base) ? isWindowsBase(path) : isAbsolute(path);
}

function hasDirectorySeparator(path, base) {
  return pathSeparators(path, base).includes("/");
}

function absolutePath(base, path) {
  const value = pathSeparators(path, base);
  if (isWindowsBase(base)) return pathSeparators(win32.resolve(base, value), base);
  if (isDrivePath(value)) return pathSeparators(win32.normalize(value), value);
  return posix.resolve(base, value);
}

function normalizePathResult(anchor, rawSegments, fixtureDirs, anchors) {
  const base = anchors[anchor];
  const first = rawSegments.find((part) => part.length > 0) ?? "";
  const windows = isWindowsBase(base) || isDrivePath(first);
  const normalized = windows
    ? win32.join(...rawSegments).replaceAll("\\", "/")
    : posix.join(...rawSegments);
  const temporary = !windows && anchor === "cwd" && TEMP_PREFIXES.test(normalized);
  const segments = normalized.split("/").filter((s) => s && s !== ".");
  const kind = temporary
    ? "temp"
    : segments.some((segment) => fixtureDirs.has(segment))
      ? "fixture"
      : "repo";
  return {
    kind,
    anchor,
    key: absolutePath(base, normalized),
    normalized,
    fixedRoot: hasIndependentRoot(normalized, base),
  };
}

function markAbsolute(resolved, absolute) {
  return absolute ? { ...resolved, absolute: true } : resolved;
}

function directoryName(path, base) {
  const style = isWindowsBase(base) || isDrivePath(path) ? win32 : posix;
  return pathSeparators(style.dirname(path), base);
}

function parentOperand(target, base) {
  if (!target.absolute || isAbsolute(target.normalized)) {
    return directoryName(target.normalized, base);
  }
  const style = isWindowsBase(target.key) ? win32 : posix;
  return style.relative(base, style.dirname(target.key));
}

function fileUrlPath(input, base) {
  try {
    return fileURLToPath(input, { windows: isWindowsBase(base) });
  } catch {
    return null;
  }
}

function relativeFileUrl(input, filename) {
  const windows = isWindowsBase(filename);
  const path = windows ? win32 : posix;
  try {
    const url = new URL(input, pathToFileURL(filename, { windows }));
    const destination = fileURLToPath(url, { windows });
    if (
      windows &&
      win32.parse(filename).root.toLowerCase().replaceAll("/", "\\") !==
        win32.parse(destination).root.toLowerCase()
    ) {
      return destination;
    }
    return path.relative(path.dirname(filename), destination);
  } catch {
    return null;
  }
}

module.exports = {
  absolutePath,
  directoryName,
  fileUrlPath,
  hasDirectorySeparator,
  hasIndependentRoot,
  isAbsoluteOperand,
  markAbsolute,
  normalizePathResult,
  parentOperand,
  pathOperands,
  relativeFileUrl,
};
