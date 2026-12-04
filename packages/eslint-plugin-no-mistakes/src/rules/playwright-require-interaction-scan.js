"use strict";

const { isFunction, traverse, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { argumentAt } = require("./logical-call");
const { resolveModuleBinding } = require("./module-binding");
const { helperArguments } = require("./playwright-navigation-helper-arguments");
const { createResolver } = require("./playwright-require-interaction-api");
const { trialOnly } = require("./playwright-require-interaction-trial");
const {
  fixtureBindings,
  navigationMemberName,
  valueOf,
} = require("./playwright-navigation-bindings");

const ACTIONS = new Set([
  "check",
  "click",
  "dblclick",
  "dragTo",
  "fill",
  "press",
  "pressSequentially",
  "selectOption",
  "setInputFiles",
  "tap",
  "type",
  "uncheck",
]);

const SCAN_BUDGET = 512;
const PLAYWRIGHT_CALLBACKS = { step: "test", poll: "expect" };

function scanCallback(fn, context) {
  const state = {
    navigates: false,
    acts: false,
    opaque: false,
    budget: SCAN_BUDGET,
    active: new Set(),
    resolveApi: createResolver(context),
  };
  inspect(fn, fixtureBindings(fn, context), context, state);
  return { navigates: state.navigates, acts: state.acts, opaque: state.opaque };
}

function inspect(fn, bindings, context, state) {
  if (!fn?.body || state.active.has(fn)) return;
  if (state.budget <= 0) {
    state.opaque = true;
    return;
  }
  state.budget -= 1;
  state.active.add(fn);
  traverse(
    context,
    fn.body,
    (child) => {
      if (child.type === "CallExpression") noteCall(child, bindings, context, state);
    },
    fn,
  );
  state.active.delete(fn);
}

function noteCall(node, bindings, context, state) {
  if (node.optional || !node.callee) return;
  const callee = unwrapExpression(node.callee);
  if (callee?.type === "MemberExpression" && !callee.optional) {
    const receiver = valueOf(callee.object, context, bindings);
    const method = receiver?.page ? navigationMemberName(callee, context) : null;
    if (receiver?.kind === "page" && method === "goto") state.navigates = true;
    if (
      (receiver?.kind === "page" || receiver?.kind === "locator") &&
      ACTIONS.has(method) &&
      !trialOnly(node, context)
    ) {
      state.acts = true;
    }
    if (pointerDevice(callee.object, context, bindings)) state.acts = true;
  }
  const forwarded = callbackBinding(callee, bindings, context);
  if (forwarded) followBound(forwarded, node, bindings, context, state);
  const local = localFunction(callee, context) || (isFunction(callee) ? callee : null);
  if (local) followBound(local, node, bindings, context, state);
  else if (foreignCallee(callee, context) && receivesPage(node, context, bindings)) {
    state.opaque = true;
  } else if (playwrightCallback(callee, context, state.resolveApi)) {
    scanCallbacks(node, bindings, context, state);
  }
}

function followBound(fn, call, bindings, context, state) {
  const args = helperArguments(fn, call, context, bindings);
  bindCallbacks(fn, call, args, bindings, context);
  inspect(fn, args, context, state);
}

function foreignCallee(callee, context) {
  const fact = resolveModuleBinding(callee, context);
  return Boolean(fact?.source && fact.source !== "@playwright/test");
}

function receivesPage(call, context, bindings) {
  for (const argument of call.arguments ?? []) {
    if (!argument) continue;
    if (
      argument.type === "SpreadElement" ||
      carriesPage(argument, context, bindings) ||
      pointerDevice(argument, context, bindings)
    ) {
      return true;
    }
  }
  return false;
}

function carriesPage(node, context, bindings) {
  node = unwrapExpression(node);
  if (!node) return false;
  if (node.type === "ArrayExpression") {
    return node.elements.some(
      (element) =>
        element && element.type !== "SpreadElement" && carriesPage(element, context, bindings),
    );
  }
  const value = valueOf(node, context, bindings);
  if (value?.kind === "page" || value?.kind === "locator") return true;
  if (value?.kind !== "fixtures") return false;
  for (const inner of value.fixtures.values()) {
    if (inner?.kind === "page" || inner?.kind === "locator") return true;
  }
  return false;
}

function pointerDevice(node, context, bindings, seen = new Set()) {
  node = unwrapExpression(node);
  if (node?.type === "MemberExpression" && !node.optional) {
    const receiver = valueOf(node.object, context, bindings);
    if (receiver?.kind === "page") {
      const name = navigationMemberName(node, context);
      return name === "keyboard" || name === "mouse";
    }
  }
  if (node?.type !== "Identifier" || seen.has(node)) return false;
  seen.add(node);
  const variable = resolveVariable(node, context);
  const bound = variable ? bindings.get(variable) : undefined;
  if (bound?.kind === "input") return bound.device === "keyboard" || bound.device === "mouse";
  const init = stableConstInitializer(node, context, new Set());
  return init ? pointerDevice(init, context, bindings, seen) : false;
}

function scanCallbacks(node, bindings, context, state) {
  for (const argument of node.arguments ?? []) {
    const fn = callbackFunction(argument, bindings, context);
    if (fn) inspect(fn, bindings, context, state);
  }
}

function bindCallbacks(fn, call, args, bindings, context) {
  for (const [index, param] of fn.params.entries()) {
    const name = param?.type === "AssignmentPattern" ? param.left : param;
    const supplied = argumentAt(call.arguments, index);
    const source =
      param?.type === "AssignmentPattern" && supplied === undefined ? param.right : supplied;
    const callback = callbackFunction(source, bindings, context);
    if (!callback || name?.type !== "Identifier") continue;
    const variable = resolveVariable(name, context);
    if (
      variable &&
      !variable.references.some((reference) => reference.isWrite() && !reference.init)
    ) {
      args.set(variable, { kind: "callback", fn: callback });
    }
  }
}

function callbackFunction(node, bindings, context) {
  node = unwrapExpression(node);
  if (!node || node.type === "SpreadElement") return null;
  if (isFunction(node)) return node;
  return localFunction(node, context) || callbackBinding(node, bindings, context);
}

function callbackBinding(node, bindings, context, seen = new Set()) {
  if (node?.type !== "Identifier" || seen.has(node)) return null;
  seen.add(node);
  const variable = resolveVariable(node, context);
  const bound = variable ? bindings.get(variable) : undefined;
  if (bound?.kind === "callback") return bound.fn;
  const init = stableConstInitializer(node, context, new Set());
  return init ? callbackBinding(unwrapExpression(init), bindings, context, seen) : null;
}

function playwrightCallback(callee, context, resolveApi) {
  const member = unwrapExpression(callee);
  if (member?.type !== "MemberExpression" || member.optional) return false;
  const name = navigationMemberName(member, context);
  const ownerName = PLAYWRIGHT_CALLBACKS[name];
  if (!ownerName) return false;
  if (resolveApi(member.object)?.kind === ownerName) return true;
  const owner = resolveModuleBinding(member.object, context);
  return (
    owner?.status === "export" &&
    owner.source === "@playwright/test" &&
    owner.exported === ownerName
  );
}

function mergeEffects(parts) {
  const flag = (key) => parts.some((part) => part[key]);
  return { navigates: flag("navigates"), acts: flag("acts"), opaque: flag("opaque") };
}

module.exports = { mergeEffects, scanCallback };
