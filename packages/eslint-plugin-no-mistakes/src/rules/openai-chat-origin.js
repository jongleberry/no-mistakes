"use strict";

const { isFunction, traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { memberOrigin } = require("./openai-chat-object");
const {
  SDK,
  OTHER,
  UNKNOWN,
  sdk,
  other,
  unknown,
  constString,
  segmentName,
  pathOf,
  moduleOrigin,
  importOrigin,
  merge,
} = require("./openai-chat-path");

const MAX_DEPTH = 8;

function hasLaterWrite(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function singleInit(node, context, variable = resolveVariable(node, context)) {
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  return def.node.init;
}

function localCallable(node, context, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (isFunction(node)) return { kind: "function", node };
  if (node.type === "ClassExpression") return { kind: "class", node };
  if (node.type !== "Identifier" || seen.has(node)) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    (def.type === "FunctionName" || def.type === "ClassName" || isFunction(def.node)) &&
    hasLaterWrite(node, context)
  ) {
    return null;
  }
  if (def.type === "FunctionName") return { kind: "function", node: def.node };
  if (def.type === "ClassName") return { kind: "class", node: def.node };
  const initNode = singleInit(node, context, variable);
  if (!initNode) return null;
  const init = unwrapSequence(unwrapExpression(initNode));
  if (isFunction(init)) return { kind: "function", node: init };
  if (init?.type === "ClassExpression") return { kind: "class", node: init };
  return init?.type === "Identifier" ? localCallable(init, context, new Set(seen).add(node)) : null;
}

function classifyClass(classNode, context, modules, seen, depth) {
  if (!classNode || seen.has(classNode) || depth > MAX_DEPTH) return unknown();
  const hasReturn = classNode.body?.body?.some((member) => {
    if (member.kind !== "constructor" || !member.value?.body) return false;
    let found = false;
    traverse(
      context,
      member.value.body,
      (child) => {
        if (child.type === "ReturnStatement") found = true;
      },
      member.value,
    );
    return found;
  });
  if (hasReturn) return unknown();
  if (!classNode.superClass) return other();
  const next = new Set(seen).add(classNode);
  const superLocal = localCallable(classNode.superClass, context);
  if (superLocal?.kind === "class") {
    return classifyClass(superLocal.node, context, modules, next, depth + 1);
  }
  const superOrigin = classify(classNode.superClass, context, modules, next, depth + 1);
  if (superOrigin.status === SDK) return sdk();
  if (superOrigin.status === OTHER && isExternalBinding(classNode.superClass, context)) {
    return other();
  }
  return unknown();
}

function functionResult(fn, context, modules, seen, depth) {
  if (seen.has(fn) || !fn.body || depth > MAX_DEPTH) return unknown();
  const next = new Set(seen).add(fn);
  if (fn.body.type !== "BlockStatement")
    return classify(fn.body, context, modules, next, depth + 1);
  const values = [];
  traverse(
    context,
    fn.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    fn,
  );
  if (values.length === 0) return other();
  return values
    .map((value) => (value ? classify(value, context, modules, next, depth + 1) : other()))
    .reduce(merge);
}

function isExternalBinding(node, context, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return false;
  if (node.type === "AwaitExpression") return isExternalBinding(node.argument, context, seen);
  if (node.type === "ImportExpression" || resolveModuleBinding(node, context)) return true;
  if (node.type !== "Identifier") return false;
  const init = singleInit(node, context);
  return init ? isExternalBinding(init, context, new Set(seen).add(node)) : false;
}

function classifyNew(callee, context, modules, seen, depth) {
  callee = unwrapSequence(unwrapExpression(callee));
  if (!callee || depth > MAX_DEPTH) return unknown();
  const local = localCallable(callee, context);
  if (local?.kind === "class") return classifyClass(local.node, context, modules, seen, depth + 1);
  if (local?.kind === "function") return unknown();
  const origin = classify(callee, context, modules, seen, depth + 1);
  if (origin.status === SDK) return sdk();
  const root = callee.type === "MemberExpression" ? pathOf(callee, context, false).root : callee;
  return origin.status === OTHER && isExternalBinding(root, context) ? other() : unknown();
}

function classifyCall(node, context, modules, seen, depth) {
  const binding = resolveModuleBinding(node, context);
  if (binding) return moduleOrigin(binding, modules);
  const callee = unwrapSequence(unwrapExpression(node.callee));
  if (node.type === "NewExpression") return classifyNew(callee, context, modules, seen, depth);
  const local = localCallable(callee, context);
  if (local?.kind === "function")
    return functionResult(local.node, context, modules, seen, depth + 1);
  if (local?.kind === "class") return unknown();
  const origin = classify(callee, context, modules, seen, depth + 1);
  return origin.status === SDK && origin.segments.length === 0 ? sdk() : unknown();
}

const CONCRETE_OTHER = new Set([
  "Literal",
  "TemplateLiteral",
  "ObjectExpression",
  "ArrayExpression",
  "JSXElement",
  "JSXFragment",
  "BinaryExpression",
  "UnaryExpression",
  "UpdateExpression",
]);

function classifyIdentifier(node, context, modules, seen, depth) {
  const variable = resolveVariable(node, context);
  if (
    node.name === "undefined" &&
    !variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable")
  ) {
    return other();
  }
  if (!variable || seen.has(variable) || variable.defs.length !== 1) return unknown();
  const def = variable.defs[0];
  if (def.type === "ClassName") return unknown();
  if (def.type === "FunctionName") return hasLaterWrite(node, context) ? unknown() : other();
  const fact = resolveModuleBinding(node, context);
  if (fact) return moduleOrigin(fact, modules);
  const init = singleInit(node, context, variable);
  if (!init) return unknown();
  return classify(init, context, modules, new Set(seen).add(variable), depth + 1);
}

function classify(node, context, modules, seen = new Set(), depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return unknown();
  if (node.type === "NewExpression" || node.type === "CallExpression") {
    return classifyCall(node, context, modules, seen, depth);
  }
  if (node.type === "AwaitExpression")
    return classify(node.argument, context, modules, seen, depth + 1);
  if (node.type === "YieldExpression") return unknown();
  if (node.type === "AssignmentExpression") {
    const right = classify(node.right, context, modules, seen, depth + 1);
    const logical = node.operator === "||=" || node.operator === "&&=" || node.operator === "??=";
    return logical ? merge(classify(node.left, context, modules, seen, depth + 1), right) : right;
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return merge(
      classify(left, context, modules, seen, depth + 1),
      classify(right, context, modules, seen, depth + 1),
    );
  }
  if (node.type === "ImportExpression") return importOrigin(node, modules);
  if (node.type === "MemberExpression") return memberOrigin(node, context, modules, seen, classify);
  if (CONCRETE_OTHER.has(node.type) || isFunction(node)) return other();
  if (node.type === "Identifier") return classifyIdentifier(node, context, modules, seen, depth);
  return unknown();
}

module.exports = { OTHER, SDK, UNKNOWN, classify, constString, pathOf, segmentName };
