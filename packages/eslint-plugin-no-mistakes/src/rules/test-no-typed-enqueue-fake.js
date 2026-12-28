"use strict";

const { options, rule } = require("../helpers");
const { bunExport } = require("./module-mock-framework");
const { ruleSuppression } = require("../rule-suppression");
const { isTransparentExpression } = require("./async-ast");
const { isUnresolved, moduleLoad } = require("./module-load");
const { reportUnanalyzable, UNANALYZABLE_SCHEMA } = require("./rule-unanalyzable");
const { memberPropertyName } = require("./logical-call");
const {
  excludedExport,
  opaqueFrameworkReceiver,
  stableLetLoad,
  unresolvedTypedTarget,
} = require("./test-no-typed-enqueue-fake-opaque");
const {
  isFrameworkMockType,
  isFrameworkReceiver,
  typeArgParams,
} = require("./test-no-typed-enqueue-fake-helpers");
const {
  findMockedCall,
  isChainedIntoBehaviorCall,
  isMockBehaviorMethod,
} = require("./test-no-typed-enqueue-fake-mocked");
const { enqueueTargets } = require("./test-no-typed-enqueue-fake-targets");

const id = "test-no-typed-enqueue-fake";

function exportPattern(pattern) {
  if (pattern === undefined) return null;
  try {
    return new RegExp(pattern);
  } catch (cause) {
    throw new Error(`${id}: singleExportPattern must be a valid regular expression`, { cause });
  }
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "require enqueue fakes to declare their argument tuple explicitly",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        properties: {
          singleExportPattern: { type: "string", pattern: "\\S" },
          moduleGlobs: { type: "array", items: { type: "string", pattern: "\\S" } },
          unanalyzable: UNANALYZABLE_SCHEMA,
        },
        additionalProperties: false,
      },
    ],
    messages: {
      typedEnqueueFake:
        "Type the enqueue fake with an explicit argument tuple, or use the real function with a mocked queue.",
      unanalyzable:
        "Cannot tell whether {{subject}} is an enqueue export. Use a static import or require.",
    },
  },
  (context) => {
    const { singleExportPattern, moduleGlobs = [] } = options(context);
    const exportMatcher = exportPattern(singleExportPattern);
    if (!exportMatcher && moduleGlobs.length === 0) return {};
    const { sourceCode } = context;
    const suppressed = ruleSuppression(context, id);

    const { matchesTarget, hasTypedEnqueueArg } = enqueueTargets(
      sourceCode,
      exportMatcher,
      moduleGlobs,
    );

    function checkMockedCall(node, mocked) {
      const { argument, callee } = mocked;
      const unresolved =
        isUnresolved(moduleLoad(argument, context)) || stableLetLoad(argument, context);
      if (!isFrameworkReceiver(callee.object, sourceCode)) {
        if (
          unresolved &&
          opaqueFrameworkReceiver(callee.object, sourceCode) &&
          !suppressed(node) &&
          !excludedExport(argument, exportMatcher)
        ) {
          reportUnanalyzable(context, node, "this enqueue fake");
        }
        return;
      }
      if (matchesTarget(argument)) {
        report(node);
      } else if (!suppressed(node) && !excludedExport(argument, exportMatcher) && unresolved) {
        reportUnanalyzable(context, node, "this enqueue fake");
      }
    }

    function report(node) {
      if (!suppressed(node)) context.report({ node, messageId: "typedEnqueueFake" });
    }

    return {
      CallExpression(node) {
        let callee = node.callee;
        let typeNode = node;
        while (isTransparentExpression(callee)) {
          if (callee.type === "TSInstantiationExpression") typeNode = callee;
          callee = callee.expression;
        }
        if (typeArgParams(typeNode)?.length && bunExport(callee, context, "mock")) {
          if (hasTypedEnqueueArg(typeArgParams(typeNode))) report(node);
          return;
        }
        if (callee?.type !== "MemberExpression" || callee.computed) return;
        const method = memberPropertyName(callee);
        if (isMockBehaviorMethod(method)) {
          if (isChainedIntoBehaviorCall(node)) return;
          const mocked = findMockedCall(callee.object, context);
          if (mocked) checkMockedCall(node, mocked);
          return;
        }
        if (method !== "fn") return;
        if (!isFrameworkReceiver(callee.object, sourceCode)) {
          if (
            unresolvedTypedTarget(typeArgParams(typeNode), context, exportMatcher) &&
            opaqueFrameworkReceiver(callee.object, sourceCode) &&
            !suppressed(node)
          ) {
            reportUnanalyzable(context, node, "this enqueue fake");
          }
          return;
        }
        if (hasTypedEnqueueArg(typeArgParams(typeNode))) {
          report(node);
        } else if (
          !suppressed(node) &&
          (isUnresolved(moduleLoad(callee, context)) ||
            stableLetLoad(callee, context) ||
            unresolvedTypedTarget(typeArgParams(typeNode), context, exportMatcher))
        ) {
          reportUnanalyzable(context, node, "this enqueue fake");
        }
      },
      TSTypeReference(node) {
        if (
          isFrameworkMockType(node.typeName, sourceCode) &&
          hasTypedEnqueueArg(typeArgParams(node))
        ) {
          report(node);
        }
      },
    };
  },
);
