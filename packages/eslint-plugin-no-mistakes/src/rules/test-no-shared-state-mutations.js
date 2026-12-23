"use strict";

const { unwrapExpression } = require("./async-ast");
const { isModuleMutable, isResetAssignment } = require("./test-no-shared-state-analysis");
const {
  collectPatternNames,
  isMutableInitializer,
  mutatingCallPropertyName,
  mutatingCallTarget,
  mutationPath,
  mutationRootName,
  mutationSegments,
} = require("./test-no-shared-state-helpers");
const { assignmentResets } = require("./test-no-shared-state-resets");

function createMutationHandlers({
  cleanupTracker,
  context,
  depths,
  isHook,
  mutableTopLevel,
  registryReports,
}) {
  function rememberWrite(node, name, segments) {
    registryReports.remember(node, name, null, depths.test(), depths.setup(), segments);
  }

  function reportWrite(node, target) {
    if (target.type === "MemberExpression")
      rememberWrite(node, mutationRootName(target), mutationSegments(target.object));
    for (const name of collectPatternNames(target)) rememberWrite(node, name, null);
  }

  function rememberSetupCleanup(node, name, cleanup) {
    if (
      name &&
      depths.setup() > 0 &&
      mutableTopLevel.has(name) &&
      isModuleMutable({ context, mutableTopLevel, node, name })
    ) {
      cleanupTracker.remember(cleanup);
      cleanupTracker.rememberPendingBeforeAll(cleanup);
    }
  }

  function rememberCall(node) {
    const { name, path, segments } = mutatingCallTarget(node);
    if (mutatingCallPropertyName(node) === "clear") {
      rememberSetupCleanup(node, name, path);
    }
    registryReports.remember(node, name, path, depths.test(), depths.setup(), segments);
  }

  function rememberAssignmentCleanup(node) {
    if (depths.setup() === 0) return;
    for (const reset of assignmentResets(node, isHook, context))
      rememberSetupCleanup(node, reset.name, reset);
    if (!isResetAssignment(node, isMutableInitializer)) return;
    if (node.left.type === "Identifier") {
      rememberSetupCleanup(node, node.left.name, node.left.name);
      return;
    }
    rememberSetupCleanup(node, mutationRootName(node.left), mutationPath(node.left.object));
  }

  const reportAssignment = (node) => reportWrite(node, node.left);
  const reportUpdate = (node) => reportWrite(node, unwrapExpression(node.argument));

  return {
    mutationWalk: {
      context,
      onAssignment: (assignment) => {
        rememberAssignmentCleanup(assignment);
        reportAssignment(assignment);
      },
      onCall: rememberCall,
      onUpdate: reportUpdate,
    },
    rememberAssignmentCleanup,
    rememberCall,
    reportAssignment,
    reportUpdate,
  };
}

module.exports = {
  createMutationHandlers,
};
