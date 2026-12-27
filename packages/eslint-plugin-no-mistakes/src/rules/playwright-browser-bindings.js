"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const {
  importRegistrar,
  memberApi,
  registrarRequireSource,
  untracedCall,
} = require("./playwright-import-registrar");
const { literalString } = require("./module-mock-helpers");
const { staticString } = require("./playwright-static-call-alias");
const { identityCallback } = require("./playwright-navigation-bindings");

function createBrowserBindings(context, modules, { navigation = false, assertions = false } = {}) {
  function memberKey(node) {
    if (!node.computed && node.property.type === "Identifier") return node.property.name;
    return staticString(node.property, context);
  }

  function propertyKey(property) {
    if (property.computed) return staticString(property.key, context);
    return property.key.type === "Identifier" ? property.key.name : literalString(property.key);
  }

  function patternKeyForName(pattern, name) {
    const match = pattern.properties.find((prop) => {
      if (prop.type !== "Property") return false;
      const target = prop.value.type === "AssignmentPattern" ? prop.value.left : prop.value;
      return target.type === "Identifier" && target.name === name;
    });
    return match ? propertyKey(match) : null;
  }

  function resolveMember(owner, key) {
    if (assertions && owner?.kind === "namespace" && key === "expect") return { kind: "expect" };
    return memberApi(owner, key, navigation);
  }

  function resolveRegistrar(node, seen = new Set()) {
    node = unwrapExpression(node);
    if (node.type === "MemberExpression") {
      return resolveMember(resolveRegistrar(node.object, seen), memberKey(node));
    }
    if (node.type === "CallExpression") {
      const cjs = registrarRequireSource(node, context, navigation);
      if (cjs && modules.has(cjs)) return { kind: "namespace", source: cjs };
      const api = resolveRegistrar(node.callee, seen);
      return api?.kind === "extend" || api?.kind === "mergeTests" ? { kind: "test" } : null;
    }
    if (node.type !== "Identifier") return null;
    const variable = resolveVariable(node, context);
    if (!variable || seen.has(variable) || variable.defs.length !== 1) return null;
    seen = new Set(seen);
    seen.add(variable);
    const def = variable.defs[0];
    if (def.type === "ImportBinding") {
      return importRegistrar(def, modules, (source, imported) =>
        resolveMember({ kind: "namespace", source }, imported),
      );
    }
    if (def.type !== "Variable") return null;
    const initial = def.node.init
      ? def.node.id.type === "Identifier"
        ? resolveRegistrar(def.node.init, seen)
        : def.node.id.type === "ObjectPattern"
          ? resolveMember(
              resolveRegistrar(def.node.init, seen),
              patternKeyForName(def.node.id, node.name),
            )
          : null
      : null;
    if (!isReassigned(node, context)) return initial;
    const assigned =
      initial ||
      variable.references.some((ref) => {
        const parent = ref.isWrite() && !ref.init ? ref.identifier.parent : null;
        return (
          parent?.type === "AssignmentExpression" &&
          parent.left === ref.identifier &&
          resolveRegistrar(parent.right, seen)
        );
      });
    return assigned ? { kind: "opaque", reason: "reassigned Playwright test binding" } : null;
  }

  function resolveCallback(node, seen = new Set()) {
    node = unwrapExpression(node);
    if (isFunction(node)) return { kind: "fn", fn: node };
    if (
      node.type === "CallExpression" &&
      node.callee.type === "MemberExpression" &&
      memberKey(node.callee) === "bind"
    ) {
      if (node.arguments.length > 1 || node.arguments.some((arg) => arg.type === "SpreadElement")) {
        return { kind: "opaque", node };
      }
      return resolveCallback(node.callee.object, seen);
    }
    if (node.type === "Identifier") {
      const variable = resolveVariable(node, context);
      if (variable && !seen.has(variable) && variable.defs.length === 1) {
        const def = variable.defs[0];
        if (
          def.type === "FunctionName" &&
          !variable.references.some((ref) => ref.isWrite() && !ref.init)
        ) {
          return isFunction(def.node) ? { kind: "fn", fn: def.node } : { kind: "bodyless" };
        }
        if (
          def.type === "Variable" &&
          def.node.id.type === "Identifier" &&
          def.node.init &&
          !isReassigned(node, context)
        ) {
          seen.add(variable);
          return resolveCallback(def.node.init, seen);
        }
      }
    }
    return { kind: "opaque", node };
  }

  function callbackSlot(slot, kind) {
    if (slot.type === "SpreadElement") {
      return { kind: "opaque", node: slot, reason: `spread ${kind} arguments` };
    }
    const resolved = resolveCallback(slot);
    if (resolved.kind === "bodyless") return null;
    return resolved.kind === "fn"
      ? resolved
      : { kind: "opaque", node: slot, reason: `unresolved ${kind} callback` };
  }

  function extractCallTarget(
    callNode,
    { includeHooks = true, includeModifierPredicates = true } = {},
  ) {
    const api = resolveRegistrar(callNode.callee);
    if (!api) return null;
    if (api.kind === "opaque") return { kind: "opaque", node: callNode, reason: api.reason };
    const args = callNode.arguments;
    if (
      api.kind === "test" ||
      api.kind === "untraced" ||
      (api.kind === "modifier" && api.key === "only")
    ) {
      // Vitest and Jest allow a numeric timeout after the callback.
      const last = args.length === 3 ? unwrapExpression(args[2]) : null;
      const hasTimeout =
        api.kind === "untraced" && last?.type === "Literal" && typeof last.value === "number";
      const slot =
        args.length === 1 && args[0].type === "SpreadElement"
          ? callbackSlot(args[0], "test")
          : args.length < 2
            ? null
            : callbackSlot(hasTimeout ? args[1] : args.at(-1), "test");
      if (!slot) return null;
      return api.kind === "untraced" ? untracedCall(callNode, slot) : slot;
    }
    if (api.kind === "hook") {
      return !includeHooks || args.length === 0
        ? null
        : callbackSlot(args[args.length - 1], "hook");
    }
    if (api.kind === "modifier") {
      if (args.length === 0) return null;
      if (args[0].type === "SpreadElement") return callbackSlot(args[0], "test");
      const first = resolveCallback(args[0]);
      if (first.kind === "fn") return includeModifierPredicates ? first : null;
      if (args.length < 2) return null;
      const slot = args[args.length - 1];
      const resolved = callbackSlot(slot, "test");
      if (!resolved) return null;
      if (resolved.kind === "fn" || slot.type === "SpreadElement") return resolved;
      const last = unwrapExpression(slot);
      return staticString(last, context) !== null || last.type === "TemplateLiteral"
        ? null
        : resolved;
    }
    return null;
  }

  function extractStepTarget(call) {
    if (call.arguments.length < 2 || resolveRegistrar(call.callee)?.kind !== "step") return null;
    const target = resolveCallback(call.arguments[1]);
    if (target.kind === "bodyless") return null;
    return target.kind === "fn" ? target.fn : identityCallback(call.arguments[1], context);
  }

  function extractBeforeEachTarget(call) {
    const api = resolveRegistrar(call.callee);
    if (api?.kind !== "hook" || api.key !== "beforeEach" || call.arguments.length === 0) {
      return null;
    }
    const target = resolveCallback(call.arguments[call.arguments.length - 1]);
    return target.kind === "fn" ? target.fn : null;
  }

  function extractDescribeTarget(call) {
    const api = resolveRegistrar(call.callee);
    if (api?.kind !== "describe" || call.arguments.length === 0) return null;
    const target = resolveCallback(call.arguments[call.arguments.length - 1]);
    return target.kind === "fn" ? target.fn : null;
  }

  return {
    resolveRegistrar,
    extractBeforeEachTarget,
    extractCallTarget,
    extractDescribeTarget,
    extractStepTarget,
    memberKey,
    propertyKey,
  };
}

module.exports = { createBrowserBindings };
