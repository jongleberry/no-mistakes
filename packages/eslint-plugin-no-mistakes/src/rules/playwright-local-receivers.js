"use strict";

const { findContainingFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { argumentAt } = require("./logical-call");
const { isLocatorMethod } = require("./playwright-locator-catalog");
const { bindArgument, navigationMemberName, valueOf } = require("./playwright-navigation-bindings");
const { variableFor } = require("./playwright-static-call-alias");
const { importedType, typedReceiver } = require("./test-parameter-types");

// Ambient declarations have a signature but no body for localFunction to analyze.
function signature(callee, context) {
  if (callee?.type !== "Identifier") return;
  const variable = variableFor(callee, context);
  if (variable?.defs.length !== 1) return;
  const declaration = variable.defs[0].node;
  if (declaration.type !== "TSDeclareFunction") return localFunction(callee, context);
  if (!variable.references.some((ref) => ref.isWrite())) return declaration;
}

// TypeScript's explicit this parameter has no runtime argument.
function runtimeParams(fn) {
  return fn.params[0]?.name === "this" ? fn.params.slice(1) : fn.params;
}

function bindCallback(fn, context, modules, bindings) {
  const call = fn.parent;
  if (call.type !== "CallExpression" || call.optional) return;
  const index = call.arguments.indexOf(fn);
  if (index < 0 || argumentAt(call.arguments, index) !== fn) return;
  const helper = signature(unwrapExpression(call.callee), context);
  const parameter = helper && runtimeParams(helper)[index];
  if (parameter?.type !== "Identifier") return;
  const callback = parameter.typeAnnotation?.typeAnnotation;
  if (callback?.type !== "TSFunctionType") return;
  const targets = runtimeParams(fn);
  for (const [position, param] of runtimeParams(callback).entries()) {
    const target = targets[position];
    if (
      param.type !== "Identifier" ||
      param.optional ||
      target?.type !== "Identifier" ||
      target.typeAnnotation
    )
      continue;
    if (importedType(param.typeAnnotation?.typeAnnotation, "Page", context, modules))
      bindArgument(target, { kind: "page", page: target }, bindings, context);
  }
}

function receiverBindings(site, context, fixtures, modules) {
  const bindings = new Map();
  const enclosing = [];
  for (let fn = findContainingFunction(site); fn; fn = findContainingFunction(fn))
    enclosing.push(fn);
  for (const fn of enclosing.reverse()) {
    for (const [variable, value] of fixtures.get(fn) ?? []) bindings.set(variable, value);
    bindCallback(fn, context, modules, bindings);
    const parent = fn.parent;
    if (
      parent.type === "CallExpression" &&
      !parent.optional &&
      parent.arguments[0] === fn &&
      valueOf(parent.callee, context, bindings)?.kind === "pageCallback"
    ) {
      bindArgument(fn.params[0], { kind: "page", page: fn }, bindings, context);
    }
  }
  return bindings;
}

// Follow one direct return and its locator chain without expanding a call graph.
function returnsLocator(callee, context, modules, bindings) {
  const fn = signature(callee, context);
  if (!fn || fn.async || fn.generator) return false;
  if (fn.returnType && importedType(fn.returnType.typeAnnotation, "Locator", context, modules))
    return true;
  const body = fn.body;
  if (!body) return false;
  let result = unwrapExpression(
    body.type === "BlockStatement"
      ? body.body.length === 1 && body.body[0].type === "ReturnStatement" && body.body[0].argument
      : body,
  );
  const methods = [];
  while (result?.type === "CallExpression" && !result.optional) {
    const member = unwrapExpression(result.callee);
    if (member?.type !== "MemberExpression" || member.optional) return false;
    methods.push(navigationMemberName(member, context));
    result = unwrapExpression(member.object);
  }
  if (result?.type !== "Identifier") return false;
  const variable = variableFor(result, context);
  const kind = typedReceiver(variable, "Page", context, modules)
    ? "page"
    : typedReceiver(variable, "Locator", context, modules)
      ? "locator"
      : bindings.get(variable)?.kind;
  if (!methods.length) return kind === "locator";
  return (
    isLocatorMethod(methods.pop(), kind) &&
    methods.every((method) => isLocatorMethod(method, "locator"))
  );
}

module.exports = { receiverBindings, returnsLocator };
