"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { literalString } = require("./logical-call");
const {
  absolutePath,
  directoryName,
  fileUrlPath,
  hasIndependentRoot,
  isAbsoluteOperand,
  markAbsolute,
  normalizePathResult,
  parentOperand,
  pathOperands,
  relativeFileUrl,
} = require("./test-no-config-mirror-path-identity");
const { isTempAnchor } = require("./test-no-config-mirror-temp-anchor");
const { isUnshadowedGlobal } = require("./test-no-fixed-temp-paths-bindings");

const DEFAULT_FIXTURE_DIRS = ["fixtures", "__fixtures__", "test-cases"];
const PATH_JOIN_METHODS = new Set(["join", "resolve", "normalize"]);

function normalizeFixtureDirs(configured) {
  const raw = configured ?? DEFAULT_FIXTURE_DIRS;
  return new Set(raw.map((entry) => entry.replace(/^\/+|\/+$/g, "")).filter(Boolean));
}

function pathVariable(node, context) {
  const seen = new Set();
  let expr = unwrapExpression(node);
  while (expr?.type === "Identifier") {
    const init = unwrapExpression(stableConstInitializer(expr, context, seen));
    if (init?.type !== "Identifier") return resolveVariable(expr, context);
    expr = init;
  }
  return null;
}

function isImportMetaProp(node, prop) {
  return (
    node?.type === "MemberExpression" &&
    node.object?.type === "MetaProperty" &&
    memberPropertyName(node) === prop
  );
}

function createPathResolver(context, resolve, fixtureDirs) {
  const cwd = absolutePath(context.cwd, ".");
  const filename = absolutePath(cwd, context.filename);
  const anchors = { cwd, fileDir: directoryName(filename, cwd) };
  const normalize = (anchor, segments) =>
    normalizePathResult(anchor, segments, fixtureDirs, anchors);
  function resolveStringArg(input, env, seen) {
    const node = unwrapExpression(input);
    const direct = literalString(node);
    if (direct !== null) return direct;
    if (node?.type !== "Identifier") return null;
    const parameter = env && resolveVariable(node, context);
    if (env && parameter === env.parameter) return resolveStringArg(env.readArgument(), null, seen);
    const init = stableConstInitializer(node, context, seen);
    return init ? resolveStringArg(init, env, seen) : null;
  }

  function resolvePath(input, env = null, seen = new Set()) {
    if (typeof input === "string") return normalize("cwd", [input]);
    const node = unwrapExpression(input);
    if (!node) return null;
    if (isTempAnchor(node, resolve)) return { kind: "temp" };
    if (node.type === "Identifier") {
      const parameter = env && resolveVariable(node, context);
      if (env && parameter === env.parameter) return resolvePath(env.readArgument(), null, seen);
      if (isUnshadowedGlobal(node, "__dirname", context)) {
        return { kind: "anchor", anchor: "fileDir" };
      }
      const init = stableConstInitializer(node, context, seen);
      return init ? resolvePath(init, env, seen) : null;
    }
    const lit = literalString(node);
    if (lit !== null) return normalize("cwd", [lit]);
    if (isImportMetaProp(node, "dirname")) return { kind: "anchor", anchor: "fileDir" };
    if (
      node.type === "NewExpression" &&
      isUnshadowedGlobal(unwrapExpression(node.callee), "URL", context)
    ) {
      const rel = resolveStringArg(node.arguments[0], env, new Set(seen));
      if (rel !== null && isImportMetaProp(unwrapExpression(node.arguments[1]), "url")) {
        return resolveFileUrl(rel);
      }
    }
    return node.type === "CallExpression" ? resolveCallPath(node, env, seen) : null;
  }

  function resolveFileUrl(relative) {
    const path = relativeFileUrl(relative, filename);
    return path === null
      ? null
      : { ...normalize("fileDir", [path]), absolute: true, urlObject: true };
  }

  function resolveCallPath(node, env, seen) {
    const callee = unwrapExpression(node.callee);
    const binding = resolve(callee);
    if (
      callee?.type === "MemberExpression" &&
      memberPropertyName(callee) === "cwd" &&
      isUnshadowedGlobal(unwrapExpression(callee.object), "process", context)
    ) {
      return { kind: "anchor", anchor: "cwd" };
    }
    if (binding === "url.fileURLToPath") {
      const [argument, options] = node.arguments;
      const config = unwrapExpression(options);
      if (
        config &&
        !(config.type === "ObjectExpression" && config.properties.length === 0) &&
        !isUnshadowedGlobal(config, "undefined", context)
      )
        return null;
      const literal = resolveStringArg(argument, env, new Set(seen));
      if (literal === null) {
        const input = isImportMetaProp(unwrapExpression(argument), "url")
          ? resolveFileUrl("")
          : resolvePath(argument, env, seen);
        return input?.urlObject ? { ...input, urlObject: false } : null;
      }
      const path = fileUrlPath(literal, cwd);
      return path === null ? null : normalize("cwd", [path]);
    }
    if (binding === "path.dirname") return resolveDirnamePath(node.arguments[0], env, seen);
    if (
      typeof binding === "string" &&
      binding.startsWith("path.") &&
      PATH_JOIN_METHODS.has(binding.slice(5))
    ) {
      return resolveJoinedPath(node.arguments, env, seen, binding === "path.resolve");
    }
    return null;
  }

  function resolveDirnamePath(arg, env, seen) {
    const inner = unwrapExpression(arg);
    const literal = resolveStringArg(inner, env, new Set(seen));
    if (literal !== null) return normalize("cwd", [directoryName(literal, anchors.cwd)]);
    const target = resolvePath(inner, env, seen);
    if (target?.urlObject) return null;
    if (target?.kind !== "repo") return target?.kind === "temp" ? target : null;
    const resolved = normalize(target.anchor, [parentOperand(target, anchors[target.anchor])]);
    return markAbsolute(resolved, target.absolute);
  }

  function resolveJoinedPath(args, env, seen, resolving) {
    let anchor = "cwd";
    let absoluteResult = resolving;
    const parts = [];
    const resolveOperand = (arg) =>
      arg.type === "SpreadElement"
        ? null
        : (resolveStringArg(arg, env, new Set(seen)) ?? resolvePath(arg, env, new Set(seen)));
    for (const resolved of pathOperands(args, resolving, resolveOperand, anchors)) {
      if (typeof resolved === "string") {
        if (resolved.length) parts.push(resolved);
        continue;
      }
      if (resolved?.urlObject) return null;
      if (!resolved || resolved.kind === "temp" || resolved.kind === "fixture") return resolved;
      const absolute = isAbsoluteOperand(resolved, anchors);
      const first = parts.length === 0;
      if (first) {
        absoluteResult ||= absolute;
        anchor = resolved.anchor;
      }
      const fragment =
        !first && !resolving && absolute
          ? (resolved.key ?? anchors[resolved.anchor])
          : (resolved.normalized ?? ".");
      parts.push(fragment);
    }
    return markAbsolute(normalize(anchor, parts), absoluteResult);
  }

  function executionText(node, allowUrl = false) {
    const literal = resolveStringArg(node, null, new Set());
    if (literal !== null) return literal;
    const resolved = resolvePath(node);
    if (resolved?.kind !== "repo" || (resolved.urlObject && !allowUrl)) return null;
    return resolved.absolute ? resolved.key : resolved.normalized;
  }

  function resolveExecutedPath(arg, childCwd, unstableCwd = false) {
    const resolved = resolvePath(arg);
    if (
      childCwd === undefined ||
      resolved?.kind !== "repo" ||
      resolved.absolute ||
      resolved.anchor !== "cwd" ||
      hasIndependentRoot(resolved.normalized, cwd)
    )
      return resolved;
    const directory = unstableCwd ? null : resolvePath(childCwd);
    if (directory?.kind === "repo" || directory?.kind === "anchor") {
      const base = directory.key ?? anchors[directory.anchor];
      return { ...resolved, key: absolutePath(base, resolved.normalized) };
    }
    return null;
  }

  return { resolvePath, resolveExecutedPath, executionText };
}

module.exports = { createPathResolver, normalizeFixtureDirs, pathVariable };
