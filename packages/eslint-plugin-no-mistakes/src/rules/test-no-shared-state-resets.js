"use strict";

const { isTransparentExpression } = require("./async-ast");
const { findVariable } = require("./async-target-bindings");
const { rootIdentifier } = require("./import-member");
const { createFreshness } = require("./test-no-shared-state-fresh");
const { createResetTimes, plainAssignment } = require("./test-no-shared-state-hooks");
const { canRunBefore } = require("./test-no-shared-state-order");
const { createFunctionUses } = require("./test-no-shared-state-uses");

// These use a value without passing the object on.
const READS = new Set([
  "BinaryExpression",
  "ExpressionStatement",
  "TemplateLiteral",
  "UnaryExpression",
  "UpdateExpression",
]);

function createResets(context, roles) {
  const isNew = createFreshness(context);
  const usesOf = createFunctionUses(context, roles);
  const resetTimes = createResetTimes(context, roles, usesOf);
  // What a variable's references say is the same for every statement that changes it.
  const facts = new Map();

  // Can other code also run this test function? Then it can run again before the next reset.
  function canRunAgain(test) {
    const { calls, isUnread } = usesOf(test);
    return isUnread || calls.length > 0;
  }

  // Is this use in a test unable to put a shared object into the variable or hand the object on?
  function keepsNew(identifier) {
    let node = identifier;
    for (;;) {
      const { parent } = node;
      const isRead =
        parent.object === node ||
        isTransparentExpression(parent) ||
        parent.type === "AwaitExpression" ||
        (parent.type === "CallExpression" &&
          parent.callee === node &&
          parent.arguments.every(isNew));
      if (!isRead) break;
      node = parent;
    }
    const { parent } = node;
    if (parent.type === "AssignmentExpression") return parent.left === node && isNew(parent.right);
    if (parent.type === "CallExpression")
      return parent.callee !== node && rootIdentifier(parent.callee)?.name === "expect";
    return READS.has(parent.type);
  }

  function factsOf(variable) {
    const known = facts.get(variable);
    if (known) return known;
    // A scope manager without `scope.set.get` can give a variable without references.
    const writes = (variable.references ?? []).filter((ref) => ref.isWrite() && !ref.init);
    const times = resetTimes(writes, variable);
    const found = { variable, writes, times, held: new Map() };
    facts.set(variable, found);
    return found;
  }

  // The uses of the variable, by the test that holds them, or null outside every test.
  function usesByTest({ variable }) {
    const uses = new Map();
    for (const reference of variable.references) {
      if (reference.init) continue;
      const owner = roles.testAround(reference.identifier);
      if (!uses.has(owner)) uses.set(owner, []);
      uses.get(owner).push(reference);
    }
    return uses;
  }

  // Do the uses that `owner` holds keep the values of the variable new and to themselves? In a
  // test, `canHoldShared` judges the writes, because their order counts there.
  function keepsAll(found, owner, shallow) {
    const key = shallow ? "shallow" : "deep";
    if (!found.held.has(owner)) found.held.set(owner, {});
    const held = found.held.get(owner);
    held[key] ??= (found.uses.get(owner) ?? []).every((reference) => {
      const { identifier } = reference;
      if (reference.isWrite()) {
        if (owner) return true;
        const assignment = plainAssignment(identifier);
        return Boolean(assignment) && isNew(assignment.right);
      }
      return Boolean(owner) && (shallow || keepsNew(identifier));
    });
    return held[key];
  }

  // Is every value that the variable can hold at this change new, and used only by the test?
  function holdsNewValues(found, segments, test, change) {
    const { init } = found.variable.defs[0].node;
    // With `afterEach` alone, the first test gets the value from the declaration.
    if (!found.times.includes("before") && init && !isNew(init)) return false;
    found.uses ??= usesByTest(found);
    const shallow = segments.length === 0;
    return (
      keepsAll(found, null, shallow) &&
      keepsAll(found, test, shallow) &&
      !canHoldShared(found, test, change)
    );
  }

  // Non-new writes in one test. Built once, so judging each change stays linear in the file.
  function writesIn(found, test) {
    if (!found.byTest) {
      found.byTest = new Map();
      for (const write of found.writes) {
        const assignment = plainAssignment(write.identifier);
        const value = assignment?.right;
        if (value && isNew(value)) continue;
        const owner = roles.testAround(write.identifier);
        if (!found.byTest.has(owner)) found.byTest.set(owner, []);
        found.byTest.get(owner).push(assignment ?? write.identifier);
      }
    }
    return found.byTest.get(test) ?? [];
  }

  // Can a write in the test put a shared object in the variable before this change?
  function canHoldShared(found, test, change) {
    const writes = writesIn(found, test);
    if (writes.length === 0) return false;
    return canRunAgain(test) || writes.some((node) => canRunBefore(node, change, test));
  }

  function findReset(name, change) {
    const variable = findVariable(context.sourceCode.getScope(change), name);
    const found = variable && factsOf(variable);
    return { test: found?.times.length > 0 && roles.testAround(change), found };
  }

  return {
    // Is this write in a test undone before another test can see it? `segments` holds the keys
    // from the variable to the changed object, or is null when the variable itself is assigned.
    covers(name, segments, change) {
      const { test, found } = findReset(name, change);
      if (!test) return false;
      return segments === null || holdsNewValues(found, segments, test, change);
    },
    // Does a reset hide a write that can put a shared object in the variable before this change?
    hidesSharedValue(name, change) {
      const { test, found } = findReset(name, change);
      return Boolean(test) && canHoldShared(found, test, change);
    },
  };
}

module.exports = { createResets };
