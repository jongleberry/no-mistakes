"use strict";

const { requirePatterns } = require("./async-patterns");
const { foldString } = require("./folded-string");
const { canMatchPath } = require("./nullable-fetch-wrapper-glob");

const PLACEHOLDER = "{}";
const UNSPELLED = /^(?:\{\}|\/)*$/;

// The fetched path without its query string, fragment and trailing slash, or null
// when the argument spells no literal text beyond slashes. A literal `/` is a path.
function getterPath(argument, context) {
  if (!argument || argument.type === "SpreadElement") return null;
  const value = foldString(argument, context, PLACEHOLDER);
  if (typeof value !== "string") return null;
  const path = value.split(/[?#]/)[0].replace(/(?!^)\/+$/, "");
  return path !== "/" && UNSPELLED.test(path) ? null : path;
}

function requireMatchable(pattern, label) {
  const isRegex = pattern.length > 2 && pattern.startsWith("/") && pattern.endsWith("/");
  if (!isRegex && !canMatchPath(pattern)) {
    throw new Error(`${label}: '${pattern}' is not a valid pattern, it can match no fetched path`);
  }
}

// "match", "other", or "unknown". Without the option every argument matches.
function getterPathMatcher(patterns, context) {
  if (!patterns?.length) return () => "match";
  const label = "server-require-nullable-fetch-wrapper getterPathPatterns";
  const compiled = requirePatterns(patterns, label);
  for (const pattern of patterns) requireMatchable(pattern, label);
  return ({ node, invoked, direct, forwarded, isGetter }) => {
    // `.call` and `.apply` move the path, unless the callee itself is the getter.
    const moved = invoked && (forwarded.names.some(isGetter) || !direct.names.some(isGetter));
    const args = moved ? invoked.arguments : node.arguments;
    const path = getterPath(args?.[0], context);
    if (path === null) return "unknown";
    return compiled.some((pattern) => pattern.test(path)) ? "match" : "other";
  };
}

module.exports = { getterPath, getterPathMatcher };
