"use strict";

const { matchesRuntimeImport } = require("./configured-runtime-import");
const { resolveVariable } = require("./module-mock-preserve-aliases");

const CHILD_KEYS = ["block", "body", "cases", "consequent", "alternate", "finalizer", "handler"];

function isConfiguredPreservingHelper(callee, preservingHelpers, context) {
  return (
    Array.isArray(preservingHelpers) &&
    preservingHelpers.some((selector) => matchesRuntimeImport(callee, selector, context))
  );
}

function sameFileHelper(callee, unwrapExpression, context) {
  const target = unwrapExpression(callee);
  if (target?.type !== "Identifier") return null;
  const variable = resolveVariable(target, context);
  if (!variable || variable.defs.length !== 1) return null;
  if ((variable.references ?? []).some((ref) => ref.isWrite() && !ref.init)) return null;
  const [def] = variable.defs;
  if (def.type === "FunctionName" && def.node?.type === "FunctionDeclaration") {
    return def.node.generator ? null : { variable, fn: def.node };
  }
  if (
    def.type === "Variable" &&
    def.parent?.kind === "const" &&
    def.node?.id?.type === "Identifier"
  ) {
    const init = unwrapExpression(def.node.init);
    if (
      (init?.type === "ArrowFunctionExpression" || init?.type === "FunctionExpression") &&
      !init.generator
    ) {
      return { variable, fn: init };
    }
  }
  return null;
}

function forwardedParamVariable(call, helperFn, paramVariable, unwrapExpression, context) {
  if (!paramVariable) return null;
  for (let index = 0; index < call.arguments.length; index += 1) {
    const argument = call.arguments[index];
    if (argument?.type === "SpreadElement") break;
    const unwrapped = unwrapExpression(argument);
    if (unwrapped?.type === "Identifier" && resolveVariable(unwrapped, context) === paramVariable) {
      const param = helperFn.params[index];
      if (param?.type === "Identifier") return resolveVariable(param, context);
    }
  }
  return null;
}

function combinePreservationKinds(kinds, isAsync) {
  if (kinds.length === 0 || kinds.some((kind) => !kind)) return false;
  if (isAsync || kinds.includes("async")) return "async";
  if (kinds.includes("any")) return "any";
  return "sync";
}

function preservingCallKind(call, state) {
  const direct = state.realModuleCall(
    call,
    state.specifier,
    state.paramVariable,
    state.mock,
    state.context,
  );
  if (direct) return direct;
  if (isConfiguredPreservingHelper(call.callee, state.preservingHelpers, state.context)) {
    return "any";
  }
  const helper = sameFileHelper(call.callee, state.unwrapExpression, state.context);
  if (!helper || state.seen.has(helper.variable)) return false;
  const nextSeen = new Set(state.seen);
  nextSeen.add(helper.variable);
  const nextParam = forwardedParamVariable(
    call,
    helper.fn,
    state.paramVariable,
    state.unwrapExpression,
    state.context,
  );
  const result = bodyPreservationKind(helper.fn, {
    ...state,
    paramVariable: nextParam,
    seen: nextSeen,
  });
  if (!result) return false;
  return helper.fn.async ? "async" : result;
}

function expressionPreservationKind(node, constKinds, state) {
  const expr = state.unwrapExpression(node);
  if (!expr) return false;
  if (expr.type === "AwaitExpression") {
    return expressionPreservationKind(expr.argument, constKinds, state) ? "sync" : false;
  }
  if (expr.type === "Identifier") {
    return constKinds.get(resolveVariable(expr, state.context)) || false;
  }
  if (expr.type === "CallExpression") {
    return preservingCallKind(expr, state);
  }
  if (expr.type === "ObjectExpression") {
    const preserved = expr.properties.some((prop) => {
      if (prop.type !== "SpreadElement") return false;
      const kind = expressionPreservationKind(prop.argument, constKinds, state);
      return kind === "sync" || kind === "any";
    });
    return preserved ? "sync" : false;
  }
  return false;
}

function collectBlockPreservation(node, constKinds, returns, state) {
  if (state.isFunctionNode(node)) return;
  if (node.type === "VariableDeclaration" && node.kind === "const") {
    for (const declarator of node.declarations) {
      if (declarator.id.type !== "Identifier") continue;
      const kind = expressionPreservationKind(declarator.init, constKinds, state);
      if (kind) constKinds.set(resolveVariable(declarator.id, state.context), kind);
    }
    return;
  }
  if (node.type === "ReturnStatement") {
    returns.push(expressionPreservationKind(node.argument, constKinds, state));
    return;
  }
  for (const key of CHILD_KEYS) {
    const child = node[key];
    if (Array.isArray(child)) {
      for (const item of child) collectBlockPreservation(item, constKinds, returns, state);
    } else if (child?.type) {
      collectBlockPreservation(child, constKinds, returns, state);
    }
  }
}

function bodyPreservationKind(fn, state) {
  const body = state.unwrapExpression(fn.body);
  if (body.type !== "BlockStatement") {
    const kind = expressionPreservationKind(body, new Map(), state);
    return kind ? (fn.async ? "async" : kind) : false;
  }
  const constKinds = new Map();
  const returns = [];
  for (const statement of body.body) {
    collectBlockPreservation(statement, constKinds, returns, state);
  }
  return combinePreservationKinds(returns, fn.async);
}

module.exports = { bodyPreservationKind };
