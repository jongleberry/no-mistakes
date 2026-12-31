"use strict";

const { mayContainTestRegistration, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const meta = require("./test-no-shared-state-meta");
const {
  importVisitors,
  recordTopLevelRequires,
  reportOpaqueRegistration,
} = require("./test-no-shared-state-imports");

const {
  createRegistryReports,
  createViMockTracker,
  isInsideUncalledNestedFunction,
} = require("./test-no-shared-state-analysis");

const {
  collectPatternNames,
  createCleanupTracker,
  firstNamedCallbackArgument,
  isMutableInitializer,
  isKnownTestCallee,
  isTestExtendCall,
  isTestCall,
  namedCallbackArgument,
  registrationCall,
  setupCallbackKind,
} = require("./test-no-shared-state-helpers");
const { callConcurrency } = require("./test-no-shared-state-concurrency");
const { createMutationHandlers } = require("./test-no-shared-state-mutations");
const {
  createImportedTestAliases,
  recordImportedTests,
  recordTopLevelBindings,
} = require("./test-no-shared-state-aliases");
const { replayPendingCallbacks } = require("./test-no-shared-state-replay");
const { createResets } = require("./test-no-shared-state-resets");
const { createRoles } = require("./test-no-shared-state-roles");
const { createRuleHelpers } = require("./test-no-shared-state-rule-helpers");

module.exports = rule(meta, (context) => {
  if (!mayContainTestRegistration(context)) return {};
  const mutableTopLevel = new Set();
  const testCalleeNames = new Set(["it", "test", "describe"]);
  const namespaces = new Set();
  const testAliases = createImportedTestAliases(context);
  const pendingNamedCallbacks = [];
  const pendingNamedSetupCallbacks = [];
  // Every callback passed by name, with the call that registers it.
  const named = [];
  const ruleOptions = context.options?.[0] ?? {};
  const cleanupTracker = createCleanupTracker(ruleOptions);
  const viMockTracker = createViMockTracker(context, mutableTopLevel);
  const suppressed = ruleSuppression(context, "test-no-shared-state");
  const depth = { test: 0, setup: 0 };
  const {
    calleeHasProperty,
    configureSerialMode,
    isDescribeCall,
    isInlineCallback,
    resolveFunctionCallback,
  } = createRuleHelpers(context, testCalleeNames, namespaces, testAliases);
  const isSuite = (call) => isDescribeCall(call) || testAliases.isDescribeAliasCall(call.callee);
  const isSerialSuite = (call) =>
    testAliases.hasProperty(call.callee, "serial") || testAliases.isSerialAlias(call.callee);
  const roles = createRoles({
    context,
    isSuite,
    named,
    namespaces,
    testAliases,
    testCalleeNames,
  });
  const registryReports = createRegistryReports(
    context,
    mutableTopLevel,
    cleanupTracker,
    (name) => viMockTracker.isCaptured(name),
    suppressed,
    createResets(context, roles),
  );
  const mutationHandlers = createMutationHandlers({
    cleanupTracker,
    context,
    depths: { setup: () => depth.setup, test: () => depth.test },
    mutableTopLevel,
    registryReports,
  });
  function rememberNamed(call, callback) {
    const declaration = resolveFunctionCallback(call, callback);
    named.push({ call, declaration });
    return declaration;
  }
  const nested = (node) =>
    isInsideUncalledNestedFunction(node, depth.test, depth.setup, isInlineCallback, context);

  function visitTopLevelVariableDeclaration(node) {
    recordTopLevelRequires(node, testCalleeNames, namespaces, testAliases, context);
    recordTopLevelBindings(node, {
      calleeHasProperty,
      collectPatternNames,
      isKnownTestCallee,
      isMutableInitializer,
      isTestExtendCall,
      mutableTopLevel,
      namespaces,
      testAliases,
      testCalleeNames,
      viMockTracker,
    });
  }

  return {
    "Program > VariableDeclaration": visitTopLevelVariableDeclaration,
    "Program > ExportNamedDeclaration > VariableDeclaration": visitTopLevelVariableDeclaration,
    "Program:exit"() {
      replayPendingCallbacks({
        cleanupTracker,
        context,
        depth,
        isInlineCallback,
        isSerialSuite,
        mutationHandlers,
        pendingNamedCallbacks,
        pendingNamedSetupCallbacks,
        registryReports,
        roles,
        setupKind: (call) => setupCallbackKind(call, testCalleeNames, namespaces),
      });
    },
    ...importVisitors(testCalleeNames, namespaces, testAliases, recordImportedTests),
    CallExpression(node) {
      viMockTracker.collectFactoryReferences(node);
      const registered = registrationCall(node);
      if (!registered) {
        reportOpaqueRegistration(node, context, suppressed, node);
        return;
      }
      const source = node;
      node = registered;
      const isShadowed = testAliases.isShadowed(node.callee);
      const isDescribe = !isShadowed && isSuite(node);
      if (isDescribe) cleanupTracker.enterSuite(isSerialSuite(node));
      if (!isShadowed && configureSerialMode(node)) cleanupTracker.markCurrentSuiteSerial();
      const entered = !isShadowed && isTestCall(node, testCalleeNames, namespaces, context);
      if (!entered && !setupCallbackKind(node, testCalleeNames, namespaces))
        reportOpaqueRegistration(node, context, suppressed, source);
      if (entered) {
        depth.test += 1;
        cleanupTracker.enterTest(callConcurrency(node, context));
        const callback = namedCallbackArgument(node.arguments, (argument) =>
          resolveFunctionCallback(node, argument),
        );
        if (callback && !setupCallbackKind(node, testCalleeNames, namespaces))
          pendingNamedCallbacks.push({
            call: node,
            source,
            declaration: rememberNamed(node, callback),
            suiteKey: cleanupTracker.currentSuiteKey(),
            concurrent: cleanupTracker.isConcurrent(),
          });
      }
      const setupKind = !isShadowed && setupCallbackKind(node, testCalleeNames, namespaces);
      const setupCallback = setupKind && firstNamedCallbackArgument(node.arguments);
      if (setupCallback) {
        pendingNamedSetupCallbacks.push({
          source,
          declaration: rememberNamed(node, setupCallback),
          suiteKey: cleanupTracker.currentSuiteKey(),
          kind: setupKind,
        });
      }
      if (setupKind) {
        depth.setup += 1;
        cleanupTracker.beginSetup(setupKind);
      }
    },
    AssignmentExpression(node) {
      if (nested(node)) return;
      mutationHandlers.rememberAssignmentCleanup(node);
      mutationHandlers.reportAssignment(node);
    },
    UpdateExpression(node) {
      if (nested(node)) return;
      mutationHandlers.reportUpdate(node);
    },
    "CallExpression:exit"(node) {
      const original = node;
      node = registrationCall(node);
      const isShadowed = !node || testAliases.isShadowed(node.callee);
      if (!isShadowed && isTestCall(node, testCalleeNames, namespaces, context)) {
        depth.test -= 1;
        cleanupTracker.exitTest();
      }
      if (!isShadowed && setupCallbackKind(node, testCalleeNames, namespaces)) {
        depth.setup -= 1;
        cleanupTracker.endSetup();
      }
      const isInsideNested = nested(original);
      if (!isInsideNested) mutationHandlers.rememberCall(original);
      if (!isShadowed && isSuite(node)) {
        cleanupTracker.exitSuite();
      }
    },
  };
});
