const { isAbsolute, posix } = require("node:path");

function hasControlChar(text) {
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

function normalizeSourcePrefix(sourcePrefix) {
  if (typeof sourcePrefix !== "string" || hasControlChar(sourcePrefix)) {
    throw new Error(`invalid Rust coverage source prefix: ${sourcePrefix}`);
  }
  const slashed = sourcePrefix.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  if (
    !slashed ||
    isAbsolute(sourcePrefix) ||
    /^[A-Za-z]:/.test(sourcePrefix) ||
    slashed.split("/").includes("..")
  ) {
    throw new Error(`invalid Rust coverage source prefix: ${sourcePrefix}`);
  }
  return slashed;
}

function cleanSlashes(value) {
  let slashed = value.replace(/\\/g, "/");
  if (/^\/\/\?\/[A-Za-z]:\//.test(slashed)) slashed = slashed.slice(4);
  return slashed.length > 1 ? slashed.replace(/\/+$/, "") : slashed;
}

function stripPrefix(cleanedPath, prefix) {
  if (prefix === "/") return cleanedPath.startsWith("/") ? cleanedPath.slice(1) : null;
  const caseInsensitive = /^[A-Za-z]:(?:\/|$)/.test(prefix) || process.platform === "win32";
  const target = caseInsensitive ? cleanedPath.toLowerCase() : cleanedPath;
  const base = caseInsensitive ? prefix.toLowerCase() : prefix;
  return target.startsWith(`${base}/`) ? cleanedPath.slice(prefix.length + 1) : null;
}

function normalizeLcovSourcePath(rawPath, workspacePrefixes, normalizedSource) {
  const cleaned = cleanSlashes(rawPath);
  let rel = null;
  for (const prefix of workspacePrefixes) {
    rel = stripPrefix(cleaned, prefix);
    if (rel !== null) break;
  }
  if (rel === null) {
    if (cleaned.startsWith("/") || /^[A-Za-z]:(?:\/|$)/.test(cleaned)) return null;
    rel = cleaned;
  }
  const normalized = posix.normalize(rel).replace(/^\.\//, "");
  if (
    !normalized ||
    normalized === "." ||
    normalized === ".." ||
    normalized.startsWith("../") ||
    posix.isAbsolute(normalized)
  ) {
    return null;
  }
  return normalized === normalizedSource || normalized.startsWith(`${normalizedSource}/`)
    ? normalized
    : null;
}

function normalizeLcovRecords(content, workspacePrefixes, normalizedSource, outputPath) {
  const sections = [];
  const matchedFiles = new Set();
  let current = [];
  let keep = false;
  for (const line of content.replace(/\r\n/g, "\n").split("\n")) {
    if (line.startsWith("SF:")) {
      const normalized = normalizeLcovSourcePath(
        line.slice(3),
        workspacePrefixes,
        normalizedSource,
      );
      keep = normalized !== null;
      if (keep) {
        matchedFiles.add(normalized);
        current.push(`SF:${normalized}`);
      }
    } else if (line === "end_of_record") {
      if (keep) sections.push([...current, "end_of_record"].join("\n"));
      current = [];
      keep = false;
    } else if (line.length > 0) {
      current.push(line);
    }
  }
  if (!sections.length || !matchedFiles.size) {
    throw new Error(
      `llvm-cov export produced no LCOV records under ${normalizedSource}: ${outputPath}`,
    );
  }
  return `${sections.join("\n")}\n`;
}

module.exports = {
  cleanSlashes,
  hasControlChar,
  normalizeLcovRecords,
  normalizeLcovSourcePath,
  normalizeSourcePrefix,
};
