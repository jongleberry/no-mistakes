"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { logicalCall, memberPropertyName, pathAllowed } = require("./module-mock-helpers");
const {
  importFact,
  importSpellings,
  reportsUnanalyzable,
  requireModule,
  requiredMember,
  rootIdentifier,
} = require("./import-resolution");
const helpers = require("./nullable-fetch-wrapper-helpers");
const { getterPathMatcher } = require("./nullable-fetch-wrapper-path");
const { optionsSchema } = require("./nullable-fetch-wrapper-schema");

const {
  argumentContains,
  calleePath,
  dynamicComputedMember,
  collectExportedNames,
  collectFunctionOverloadReturnTypes,
  collectFunctionTypeReturns,
  compilePatterns,
  functionName,
  functionReturnAnnotation,
  hasCheckedPath,
  isExportedFunction,
  typeMatchesNullableHint,
} = helpers;

function calleeNames(callee, context) {
  const path = calleePath(callee);
  const spelled = importSpellings(rootIdentifier(callee), path, context);
  const required = requiredMember(callee, context);
  const dynamicBase = dynamicComputedMember(callee)
    ? importFact(rootIdentifier(callee), context)
    : null;
  return {
    names: [...new Set([path, ...spelled.names, required?.name].filter(Boolean))],
    unresolved:
      spelled.unresolved ||
      required?.unresolved === true ||
      requireModule(callee, context) === null ||
      Boolean(dynamicBase && !dynamicBase.typeOnly),
  };
}

function wrapperState(node, wrapper, context) {
  let current = node.parent;
  let unresolved = false;
  while (current) {
    if (current.type === "CallExpression") {
      const info = calleeNames(current.callee, context);
      const invoked = logicalCall(current);
      const forwarded = invoked ? calleeNames(invoked.callee, context) : null;
      const matched =
        (info.names.includes(wrapper) && !info.unresolved) ||
        (forwarded?.names.includes(wrapper) &&
          !forwarded.unresolved &&
          invoked.arguments.some((argument) => argumentContains(argument, node)));
      if (matched) return "inside";
      const heldArguments = invoked?.arguments ?? current.arguments;
      const holdsArgument = (argument) => argumentContains(argument, node);
      const rawHeld =
        invoked &&
        !forwarded?.names.includes(wrapper) &&
        (current.arguments ?? []).some(holdsArgument);
      const holds = (heldArguments ?? []).some(holdsArgument) || rawHeld;
      if (holds && (info.unresolved || forwarded?.unresolved)) unresolved = true;
    }
    if (
      current.type === "FunctionDeclaration" ||
      current.type === "FunctionExpression" ||
      current.type === "ArrowFunctionExpression"
    )
      return unresolved ? "unresolved" : "outside";
    current = current.parent;
  }
  return unresolved ? "unresolved" : "outside";
}

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: {
        description: "require nullable entity fetches to use a configured wrapper",
        recommended: false,
      },
      schema: [optionsSchema],
      messages: {
        wrapper:
          "Wrap nullable entity fetch '{{callee}}' in {{wrapper}} so missing entities map to null consistently.",
        unanalyzable:
          "Could not resolve whether '{{callee}}' is the configured getter or wrapper. Use a static import.",
        unanalyzablePath:
          "Cannot tell which path '{{callee}}' fetches, so getterPathPatterns cannot be checked. Write the path as a string, template or concatenation in this file.",
      },
    },
    (context) => {
      const options = context.options?.[0] ?? {};
      if (!pathAllowed(context.filename, options)) return {};
      const suppressed = ruleSuppression(context, "server-require-nullable-fetch-wrapper");
      const getterPatterns = compilePatterns(options.getterCalleePatterns);
      const nullableNames = new Set(options.nullableReturnTypeNames ?? []);
      const exportedNames = new Set();
      const functionTypes = new Map();
      const overloadReturnTypes = new Map();
      const functionStack = [];
      const matchPath = getterPathMatcher(options.getterPathPatterns, context);

      function checkReason(node) {
        const name = functionName(node, context);
        if (!isExportedFunction(node, context) && (!name || !exportedNames.has(name))) return null;
        const returnType =
          functionReturnAnnotation(node, functionTypes, context) || overloadReturnTypes.get(name);
        if (typeMatchesNullableHint(returnType, nullableNames)) return "nullable";
        return hasCheckedPath(context.filename, options) ? "inferred" : null;
      }

      const enterFunction = (node) => functionStack.push(functionStack.at(-1) ?? checkReason(node));
      const exitFunction = () => functionStack.pop();

      return {
        Program(node) {
          for (const name of collectExportedNames(node)) exportedNames.add(name);
          for (const [name, returnType] of collectFunctionTypeReturns(node)) {
            functionTypes.set(name, returnType);
          }
          for (const [name, returnType] of collectFunctionOverloadReturnTypes(
            node,
            functionTypes,
          )) {
            overloadReturnTypes.set(name, returnType);
          }
        },
        FunctionDeclaration: enterFunction,
        "FunctionDeclaration:exit": exitFunction,
        FunctionExpression: enterFunction,
        "FunctionExpression:exit": exitFunction,
        ArrowFunctionExpression: enterFunction,
        "ArrowFunctionExpression:exit": exitFunction,
        CallExpression(node) {
          const reason = functionStack.at(-1);
          if (!reason) return;
          const invoked = logicalCall(node);
          const direct = calleeNames(node.callee, context);
          const forwarded = invoked ? calleeNames(invoked.callee, context) : null;
          const names = [...direct.names, ...(forwarded?.names ?? [])];
          const unresolved = direct.unresolved || forwarded?.unresolved === true;
          const isGetter = (candidate) => getterPatterns.some((pattern) => pattern.test(candidate));
          const name = names.find(isGetter);
          const wrapped = wrapperState(node, options.requiredWrapperCallee, context);
          if (wrapped === "inside") return;
          if (suppressed(node)) return;
          const member = memberPropertyName(invoked ? invoked.callee : node.callee);
          const knownOtherMember =
            Boolean(member) &&
            !getterPatterns.some((pattern) => pattern.test(member)) &&
            !helpers.memberCouldBeQualifiedGetter(options.getterCalleePatterns, member, unresolved);
          const uncertainGetter =
            (Boolean(name) && (wrapped === "unresolved" || unresolved)) ||
            (!name && unresolved && !knownOtherMember);
          if (!uncertainGetter && !name) return;
          const path =
            reason === "nullable" && options.getterPathPatternsOnlyForInferred
              ? "match"
              : matchPath({ node, invoked, direct, forwarded, isGetter });
          if (path === "other") return;
          if (uncertainGetter || path === "unknown") {
            if (reportsUnanalyzable(context)) {
              context.report({
                node,
                messageId: uncertainGetter ? "unanalyzable" : "unanalyzablePath",
                data: { callee: name || "this call" },
              });
            }
            return;
          }
          context.report({
            node,
            messageId: "wrapper",
            data: { callee: name, wrapper: options.requiredWrapperCallee },
          });
        },
      };
    },
  ),
  {
    __test: {
      ...helpers,
      insideWrapper: (node, wrapper, context) => wrapperState(node, wrapper, context) === "inside",
    },
  },
);
