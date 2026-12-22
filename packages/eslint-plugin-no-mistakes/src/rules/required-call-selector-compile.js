"use strict";

const { valueOptionExtras } = require("./imported-call-values");
const { compileForbiddenSiblingOptions } = require("./imported-call-sibling-conflicts");
const { patternToRegExp } = require("./async-patterns");
const { normalizeRequiredProperties } = require("./imported-call-options");
const { repoRelativeFilename, stringMatches } = require("./module-mock-helpers");

function compileSelectorPattern(pattern, globSource) {
  const regexForm = pattern.startsWith("/") && pattern.endsWith("/") && pattern.length > 2;
  if (regexForm) {
    try {
      return { regex: new RegExp(pattern.slice(1, -1)), glob: false };
    } catch (error) {
      throw new Error(`Invalid selector pattern ${pattern}: ${error.message}`);
    }
  }
  const regex = patternToRegExp(globSource);
  return regex ? { regex, glob: true } : null;
}

function compileNamePatterns(patterns) {
  if (!Array.isArray(patterns)) return [];
  return patterns
    .filter((pattern) => typeof pattern === "string" && pattern)
    .map((pattern) => compileSelectorPattern(pattern, pattern)?.regex)
    .filter(Boolean);
}

function globSegment(value) {
  return value.replaceAll("%", "%25").replaceAll("/", "%2F");
}

function parseDynamicSuffix(pattern) {
  const segments = pattern.split(".");
  if (segments.length < 2 || segments[0] !== "**") return null;
  const suffix = segments.slice(1);
  if (suffix.some((segment) => !segment || segment.includes("*") || segment.includes("?"))) {
    return null;
  }
  return suffix;
}

// Globs use `.` as a segment separator. `/regex/` is tested against the dotted path.
function compileDottedPattern(pattern) {
  if (typeof pattern !== "string" || !pattern) return null;
  const compiled = compileSelectorPattern(pattern, globSegment(pattern).replaceAll(".", "/"));
  if (!compiled) return null;
  return { ...compiled, dynamicSuffix: compiled.glob ? parseDynamicSuffix(pattern) : null };
}

function compileDottedPatterns(patterns) {
  return patterns.map((pattern) => compileDottedPattern(pattern)).filter(Boolean);
}

function matchesDotted(path, patterns) {
  const segments = Array.isArray(path) ? path : path.split(".");
  const slashed = segments.map(globSegment).join("/");
  const dotted = segments.join(".");
  return patterns.some((pattern) => pattern.regex.test(pattern.glob ? slashed : dotted));
}

function matchesDynamicSuffix(parts, suffix) {
  if (!suffix || parts.length < suffix.length) return false;
  const offset = parts.length - suffix.length;
  for (let index = 0; index < suffix.length; index += 1) {
    if (parts[offset + index] !== suffix[index]) return false;
  }
  return true;
}

function matchesReceiver(receiver, patterns) {
  if (!receiver) return false;
  if (receiver.kind === "static") return matchesDotted(receiver.path, patterns);
  return patterns.some((pattern) => matchesDynamicSuffix(receiver.suffix, pattern.dynamicSuffix));
}

function selectorTarget(target, requiredProperties, forbiddenSiblingOptions) {
  const compiled = {
    optionsPosition: target.optionsPosition,
    requiredProperties,
    propertyMatch: target.propertyMatch === "all" ? "all" : "any",
  };
  if (typeof target.message === "string" && target.message) compiled.message = target.message;
  if (forbiddenSiblingOptions) compiled.forbiddenSiblingOptions = forbiddenSiblingOptions;
  return Object.assign(compiled, valueOptionExtras(target));
}

function compileCallSelectors(options) {
  const globals = [];
  const locals = [];
  const identifiers = [];
  const members = [];
  for (const target of options.targets || []) {
    // Import targets keep today's matcher. Global, local, and receiver kinds cannot share a target.
    if (!target || Array.isArray(target.sourceSpecifierPatterns)) continue;
    const hasGlobal = Array.isArray(target.globalNamePatterns);
    const hasLocal = Array.isArray(target.localNamePatterns);
    const hasReceiver = Array.isArray(target.receiverPatterns);
    const hasIdentifier = Array.isArray(target.identifierNamePatterns);
    const optionsPosition = target.optionsPosition;
    const names = normalizeRequiredProperties(target.requiredProperties);
    const forbiddenSiblingOptions = compileForbiddenSiblingOptions(target.forbiddenSiblingOptions);
    if (
      [hasGlobal, hasLocal, hasReceiver, hasIdentifier].filter(Boolean).length !== 1 ||
      !Number.isInteger(optionsPosition) ||
      optionsPosition < 1 ||
      (names.length === 0 && !forbiddenSiblingOptions)
    ) {
      continue;
    }
    const base = selectorTarget(target, names, forbiddenSiblingOptions);
    if (hasGlobal) {
      const globalNamePatterns = compileNamePatterns(target.globalNamePatterns);
      if (globalNamePatterns.length === 0) continue;
      globals.push({ ...base, globalNamePatterns });
      continue;
    }
    if (hasLocal) {
      const localNamePatterns = compileNamePatterns(target.localNamePatterns);
      if (localNamePatterns.length === 0) continue;
      locals.push({ ...base, localNamePatterns });
      continue;
    }
    if (hasIdentifier) {
      const identifierNamePatterns = compileNamePatterns(target.identifierNamePatterns);
      if (identifierNamePatterns.length === 0) continue;
      identifiers.push({ ...base, identifierNamePatterns });
      continue;
    }
    const receiverPatterns = compileDottedPatterns(target.receiverPatterns);
    const calleeNamePatterns = compileNamePatterns(target.calleeNamePatterns);
    if (receiverPatterns.length === 0 || calleeNamePatterns.length === 0) continue;
    members.push({ ...base, receiverPatterns, calleeNamePatterns });
  }
  return { globals, locals, members, identifiers };
}

function shouldCheckOptionsFile(filename, options) {
  const checked = options.checkedPathPatterns || [];
  const allowed = options.allowedPathPatterns || [];
  if (checked.length === 0 && allowed.length === 0) return true;
  const file = repoRelativeFilename(filename || "");
  if (checked.length > 0 && !stringMatches(file, checked)) return false;
  return !stringMatches(file, allowed);
}

module.exports = {
  compileCallSelectors,
  matchesDotted,
  matchesReceiver,
  shouldCheckOptionsFile,
};
