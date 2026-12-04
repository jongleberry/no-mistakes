"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const {
  isReassigned,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const {
  importRegistrar,
  memberApi,
  registrarRequireSource,
} = require("./playwright-import-registrar");
const { navigationMemberName } = require("./playwright-navigation-bindings");
const { patternKey, staticString } = require("./playwright-static-call-alias");

const MODULES = new Set(["@playwright/test"]);
// afterEach and afterAll do not satisfy navigation or the required action.
const BEFORE_HOOKS = new Set(["beforeEach", "beforeAll"]);

function createResolver(context) {
  function resolveApi(node, seen = new Set()) {
    node = unwrapExpression(node);
    if (!node) return null;
    if (node.type === "MemberExpression" && !node.optional) {
      return memberApi(resolveApi(node.object, seen), navigationMemberName(node, context), false);
    }
    if (node.type === "CallExpression" && !node.optional) {
      const required = registrarRequireSource(node, context, false);
      if (required && MODULES.has(required)) return { kind: "namespace", source: required };
      const callee = resolveApi(node.callee, seen);
      return callee?.kind === "extend" || callee?.kind === "mergeTests" ? { kind: "test" } : null;
    }
    if (node.type !== "Identifier") return null;
    const variable = resolveVariable(node, context);
    if (!variable || seen.has(variable) || variable.defs.length !== 1) return null;
    const def = variable.defs[0];
    if (def.type === "ImportBinding") {
      return importRegistrar(def, MODULES, (source, imported) =>
        memberApi({ kind: "namespace", source }, imported, false),
      );
    }
    if (def.type !== "Variable" || !def.node?.init || isReassigned(node, context)) return null;
    seen.add(variable);
    if (def.node.id.type === "Identifier") return resolveApi(def.node.init, seen);
    return memberApi(resolveApi(def.node.init, seen), bindingName(def.node.id, node.name), false);
  }

  return resolveApi;
}

function bindingName(pattern, name) {
  if (pattern?.type !== "ObjectPattern") return null;
  for (const property of pattern.properties) {
    if (property?.type !== "Property") continue;
    const value =
      property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
    if (value?.type === "Identifier" && value.name === name) return patternKey(property);
  }
  return null;
}

function callbackOf(call, context) {
  const last = call.arguments?.at(-1);
  if (!last || last.type === "SpreadElement") return null;
  const node = unwrapExpression(last);
  return isFunction(node) ? node : localFunction(node, context);
}

function classifyCall(call, resolveApi, context) {
  if (call?.type !== "CallExpression" || call.optional || !call.callee) return null;
  const api = resolveApi(call.callee);
  const fn = callbackOf(call, context);
  if (!api || !fn || api.kind === "opaque" || api.kind === "untraced") return null;
  if (api.kind === "describe") return { kind: "describe", fn, node: call };
  if (api.kind === "hook" && BEFORE_HOOKS.has(api.key)) {
    return { kind: "hook", key: api.key, fn, node: call };
  }
  if (api.kind === "test" || api.kind === "modifier") return { kind: "test", fn, node: call };
  return null;
}

function collectTags(call, context) {
  const tags = new Set();
  const args = call.arguments ?? [];
  const title = staticString(args[0], context);
  if (title) {
    for (const token of title.split(/\s+/)) {
      if (token.startsWith("@")) tags.add(token);
    }
  }
  for (const arg of args) {
    const node = optionsObject(arg, context);
    if (!node) continue;
    for (const property of node.properties) {
      if (property?.type !== "Property" || property.kind === "get" || property.kind === "set") {
        continue;
      }
      const key = property.computed ? staticString(property.key, context) : patternKey(property);
      if (key === "tag") addTag(property.value, context, tags);
    }
  }
  return tags;
}

function optionsObject(node, context, seen = new Set()) {
  node = unwrapExpression(node);
  if (node?.type === "ObjectExpression") return node;
  if (node?.type !== "Identifier") return null;
  const init = stableConstInitializer(node, context, seen);
  return init ? optionsObject(init, context, seen) : null;
}

function addTag(node, context, tags, seen = new Set()) {
  node = unwrapExpression(node);
  if (!node) return;
  if (node.type === "Identifier") {
    const init = stableConstInitializer(node, context, seen);
    if (init) addTag(init, context, tags, seen);
    return;
  }
  if (node.type === "ArrayExpression") {
    for (const element of node.elements) {
      if (element && element.type !== "SpreadElement") addTag(element, context, tags, seen);
    }
    return;
  }
  const value = staticString(node, context);
  if (value !== null) tags.add(value);
}

function contains(fn, node) {
  return Boolean(
    fn?.range && node?.range && node.range[0] >= fn.range[0] && node.range[1] <= fn.range[1],
  );
}

function hookApplies(hook, test, describes) {
  return describes.every(
    (group) => !contains(group.fn, hook.node) || contains(group.fn, test.node),
  );
}

function optedOut(test, describes, allow) {
  if (allow.size === 0) return false;
  for (const tag of test.tags) {
    if (allow.has(tag)) return true;
  }
  return describes.some(
    (group) => contains(group.fn, test.node) && [...group.tags].some((tag) => allow.has(tag)),
  );
}

module.exports = {
  classifyCall,
  collectTags,
  createResolver,
  hookApplies,
  optedOut,
};
