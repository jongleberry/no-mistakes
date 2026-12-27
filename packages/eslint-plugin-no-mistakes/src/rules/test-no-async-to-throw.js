"use strict";
const { BUN, VI_MODULES, TEST_MODULES: modules } = require("./test-modules");

const { promiseMethod } = require("./test-parameter-types");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { requirePatterns, targetMatches } = require("./async-patterns");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveModuleBinding } = require("./module-binding");
const { isExpectCallee, memberName } = require("./test-message-expect");

const patternList = { type: "array", minItems: 1, items: { type: "string", minLength: 1 } };

function compileTargets({
  asyncImports = [],
  asyncImportPatterns = [],
  asyncCallNamePatterns = [],
}) {
  const label = "test-no-async-to-throw asyncImportPatterns";
  return {
    exact: asyncImports,
    calls: requirePatterns(asyncCallNamePatterns, "test-no-async-to-throw asyncCallNamePatterns"),
    patterns: asyncImportPatterns.map((entry) => ({
      sourceSpecifierPatterns: requirePatterns(entry.sourceSpecifierPatterns, label),
      calleeNamePatterns: requirePatterns(entry.calleeNamePatterns, label),
    })),
  };
}

function importedOperation(node, context, { exact, patterns }) {
  if (!exact.length && !patterns.length) return false;
  const binding = resolveModuleBinding(node, context);
  if (binding?.status !== "export") return false;
  return (
    exact.some(({ source, name }) => binding.source === source && binding.exported === name) ||
    targetMatches(patterns, binding.source, binding.exported)
  );
}

function directCall(node) {
  if (node.type !== "BlockStatement") return node;
  if (node.body.length !== 1) return null;
  const [statement] = node.body;
  if (statement.type === "ReturnStatement") return statement.argument;
  if (statement.type === "ExpressionStatement") return statement.expression;
  return null;
}

// A synchronous wrapper can throw while evaluating arguments, before the async call.
function simpleArgument(argument) {
  const node = unwrapExpression(argument);
  if (node.type === "UnaryExpression" && node.operator === "-") {
    const operand = unwrapExpression(node.argument);
    return operand.type === "Literal" && typeof operand.value === "number";
  }
  if (node.type === "ArrayExpression")
    return node.elements.every((element) => element && simpleArgument(element));
  if (node.type === "ObjectExpression") {
    return node.properties.every(
      (property) =>
        property.type === "Property" && !property.computed && simpleArgument(property.value),
    );
  }
  return node.type === "Identifier" || node.type === "Literal" || isFunction(node);
}

function asyncSubject(subject, context, imports) {
  const fn = isFunction(subject) ? subject : localFunction(subject, context);
  if (fn?.generator) return false;
  if (fn?.async) return true;
  const call = unwrapExpression(fn ? directCall(fn.body) : subject);
  if (call?.type !== "CallExpression") return !fn && importedOperation(subject, context, imports);
  const callee = unwrapExpression(call.callee);
  const target = isFunction(callee) ? callee : localFunction(callee, context);
  // A project may reserve a call name even when its receiver is injected.
  // A visible synchronous implementation is stronger evidence than that convention.
  if (target && (!target.async || target.generator)) return false;
  if (imports.calls.length) {
    const name = callee.type === "Identifier" ? callee.name : memberName(callee);
    if (name && imports.calls.some((pattern) => pattern.test(name))) return true;
  }
  if (fn && !call.arguments.every(simpleArgument)) return false;
  return !!target || promiseMethod(callee, context) || importedOperation(callee, context, imports);
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "disallow synchronous throw assertions on async operations",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          asyncCallNamePatterns: patternList,
          asyncImports: {
            type: "array",
            items: {
              type: "object",
              additionalProperties: false,
              required: ["source", "name"],
              properties: {
                source: { type: "string", minLength: 1 },
                name: { type: "string", minLength: 1 },
              },
            },
          },
          asyncImportPatterns: {
            type: "array",
            items: {
              type: "object",
              additionalProperties: false,
              required: ["sourceSpecifierPatterns", "calleeNamePatterns"],
              properties: {
                sourceSpecifierPatterns: patternList,
                calleeNamePatterns: patternList,
              },
            },
          },
        },
      },
    ],
    messages: {
      asyncThrow:
        "toThrow observes synchronous errors. Await expect(promise).rejects.toThrow() for rejection or assert fulfillment with resolves.",
    },
  },
  (context) => {
    const imports = compileTargets(context.options[0] ?? {});
    const suppressed = ruleSuppression(context, "test-no-async-to-throw");
    if (suppressed.file) return {};
    return {
      CallExpression(node) {
        const matcher = unwrapExpression(node.callee);
        const name = memberName(matcher);
        if ((name !== "toThrow" && name !== "toThrowError") || suppressed(node)) return;
        let assertion = unwrapExpression(matcher.object);
        if (memberName(assertion) === "not") assertion = unwrapExpression(assertion.object);
        if (assertion?.type !== "CallExpression" || !matchesExpect(assertion.callee, name, context))
          return;
        const subject = unwrapExpression(assertion.arguments[0]);
        // Bun observes rejection from a callback, but still rejects a promise as the subject.
        let target = unwrapExpression(assertion.callee);
        if (memberName(target) === "soft") target = target.object;
        if (
          subject?.type !== "CallExpression" &&
          resolveModuleBinding(target, context)?.source === BUN
        )
          return;
        if (subject && asyncSubject(subject, context, imports))
          context.report({ node, messageId: "asyncThrow" });
      },
    };
  },
);

function matchesExpect(callee, name, context) {
  if (name === "toThrowError") {
    // Vitest's soft variant has the same synchronous-throw semantics; poll does not.
    let target = unwrapExpression(callee);
    if (memberName(target) === "soft") target = unwrapExpression(target.object);
    const binding = resolveModuleBinding(target, context);
    return (
      binding?.status === "export" &&
      VI_MODULES.has(binding.source) &&
      binding.exported === "expect"
    );
  }
  return isExpectCallee(callee, context, new Set(), modules, {
    allowPoll: false,
    allowForwarding: false,
  });
}
