"use strict";
const { VI_MODULES } = require("./test-modules");

const { unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { memberPropertyName } = require("./logical-call");
const { frameworkBindingModule } = require("./module-mock-framework");
const {
  childNodes,
  isCalledFunction,
  isFunctionNode,
  isInlineSetupCallback,
  isInlineTestCallback,
} = require("./test-no-shared-state-helpers");

function isInsideUncalledNestedFunction(node, testDepth, setupDepth, isInlineCallback, context) {
  if (testDepth === 0 && setupDepth === 0) return false;
  let current = node.parent;
  while (current) {
    const isUncalledFunction =
      isFunctionNode(current) &&
      !isInlineSetupCallback(current) &&
      !(isInlineCallback ? isInlineCallback(current) : isInlineTestCallback(current)) &&
      !isCalledFunction(current, context);
    if (isUncalledFunction) return true;
    current = current.parent;
  }
  return false;
}

function isModuleMutable({ context, mutableTopLevel, node, name }) {
  let scope = context.sourceCode.getScope(node);
  while (scope) {
    const get = scope.set?.get;
    const variable = typeof get === "function" ? get.call(scope.set, name) : null;
    const resolvedVariable =
      variable ||
      (typeof get !== "function" ? scope.variables?.find((item) => item.name === name) : null);

    if (!resolvedVariable) {
      scope = scope.upper;
      continue;
    }

    return (
      mutableTopLevel.has(resolvedVariable.name) &&
      (resolvedVariable.scope.type === "module" || resolvedVariable.scope.block.type === "Program")
    );
  }
  return false;
}

function isResetAssignment(node, isMutableInitializer) {
  if (node.left.type === "Identifier") return isMutableInitializer(node.right);
  return (
    node.left.type === "MemberExpression" &&
    !node.left.computed &&
    node.left.property.type === "Identifier" &&
    node.left.property.name === "length" &&
    node.right.type === "Literal" &&
    node.right.value === 0
  );
}

function walkSharedMutations(node, handlers) {
  const isSkipped =
    isFunctionNode(node) &&
    !isCalledFunction(node, handlers.context) &&
    !handlers.entersFunction?.(node);
  if (isSkipped) return;
  if (node.type === "AssignmentExpression") {
    handlers.onAssignment(node);
  } else if (node.type === "UpdateExpression") {
    handlers.onUpdate(node);
  } else if (node.type === "CallExpression") {
    handlers.onCall(node);
  }
  const walkChildren = () => {
    for (const child of childNodes(node)) walkSharedMutations(child, handlers);
  };
  if (node.type === "CallExpression" && handlers.aroundCall) {
    handlers.aroundCall(node, walkChildren);
  } else {
    walkChildren();
  }
}

function defaultVitestReceiver(node, context, seen = new Set()) {
  const current = unwrapExpression(node);
  if (current?.type !== "Identifier") return false;
  const variable = resolveVariable(current, context);
  if (!variable || variable.defs.length !== 1 || seen.has(variable)) return false;
  const def = variable.defs[0];
  if (def.node?.type === "ImportDefaultSpecifier") return def.parent?.source?.value === "vitest";
  if (
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    def.node?.id?.type !== "Identifier" ||
    !def.node.init
  ) {
    return false;
  }
  seen.add(variable);
  return defaultVitestReceiver(def.node.init, context, seen);
}

function createViMockTracker(context, mutableTopLevel) {
  const factoryReferences = new Set();
  const capturedMutables = new Set();

  function markIfCaptured(name) {
    if (name.startsWith("mock") && mutableTopLevel.has(name) && factoryReferences.has(name)) {
      capturedMutables.add(name);
    }
  }

  return {
    collectFactoryReferences(node) {
      const callee = unwrapExpression(node.callee);
      if (memberPropertyName(callee) !== "mock") return;
      const factory = node.arguments[1] && unwrapExpression(node.arguments[1]);
      if (!isFunctionNode(factory)) return;
      const object = unwrapExpression(callee.object);
      if (
        !VI_MODULES.has(frameworkBindingModule(object, context)) ||
        defaultVitestReceiver(object, context)
      ) {
        return;
      }
      for (const { identifier } of context.sourceCode.getScope(factory).through) {
        factoryReferences.add(identifier.name);
        markIfCaptured(identifier.name);
      }
    },
    isCaptured(name) {
      return capturedMutables.has(name);
    },
    markIfCaptured,
  };
}

function createRegistryReports(
  context,
  mutableTopLevel,
  cleanupTracker,
  isCaptured,
  suppressed = () => false,
  resets,
) {
  // Each changed node, with every registration of the test that holds it.
  const pending = new Map();

  function isCovered({ node, name, path, segments, suiteKey, concurrent }) {
    // Concurrent tests share the value that the last hook call assigned.
    return cleanupTracker.has(path, suiteKey)
      ? concurrent || !resets.hidesSharedValue(name, node)
      : !concurrent && resets.covers(name, segments, node);
  }

  return {
    flush() {
      for (const [node, uses] of pending) {
        if (!uses.every(isCovered) && !suppressed(node)) {
          context.report({ node, messageId: "shared" });
        }
      }
    },
    // `path` is the target of a mutating call. `segments` is the changed object
    // below `name`, or null when the variable itself is assigned.
    remember(node, name, path, testDepth, setupDepth, segments) {
      if (
        name &&
        testDepth > 0 &&
        setupDepth === 0 &&
        !isCaptured(name) &&
        isModuleMutable({ context, mutableTopLevel, node, name })
      ) {
        const suiteKey = cleanupTracker.currentSuiteKey();
        const concurrent = cleanupTracker.isConcurrent();
        const uses = pending.get(node) ?? [];
        pending.set(node, uses);
        uses.push({ node, name, path, segments, suiteKey, concurrent });
      }
    },
  };
}

module.exports = {
  createRegistryReports,
  createViMockTracker,
  isInsideUncalledNestedFunction,
  isModuleMutable,
  isResetAssignment,
  walkSharedMutations,
};
