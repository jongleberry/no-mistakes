"use strict";

const { findContainingFunction } = require("./async-ast");
const { walkSharedMutations } = require("./test-no-shared-state-analysis");
const { callConcurrency } = require("./test-no-shared-state-concurrency");
const { registrationCall } = require("./test-no-shared-state-helpers");

function standsInAny(item, functions) {
  for (let fn = findContainingFunction(item.source); fn; fn = findContainingFunction(fn))
    if (functions.has(fn)) return true;
  return false;
}

// Reads the callbacks that are passed by name, once the whole file is known. A named suite is
// read once for each call that registers it, with the hooks and the mode that apply there.
function replayPendingCallbacks(state) {
  const { cleanupTracker, context, depth, mutationHandlers, registryReports, roles } = state;
  const hooks = state.pendingNamedSetupCallbacks.filter(({ declaration }) => declaration);
  const callbacks = state.pendingNamedCallbacks.filter(({ declaration }) => declaration);
  const bySource = new Map([...hooks, ...callbacks].map((item) => [item.source, item]));
  const reached = new Set();
  const active = new Set();

  function walkNamed(item) {
    if (!item) return;
    reached.add(item);
    // A suite can register itself.
    if (active.has(item.declaration)) return;
    active.add(item.declaration);
    walkSharedMutations(item.declaration.body, handlers);
    active.delete(item.declaration);
  }

  function walkSetup(kind, suiteKey, walk) {
    const previous = depth.setup;
    depth.setup = 1;
    cleanupTracker.beginSetup(kind, suiteKey);
    walk();
    cleanupTracker.endSetup();
    depth.setup = previous;
  }

  const handlers = {
    ...mutationHandlers.mutationWalk,
    entersFunction: state.isInlineCallback,
    aroundCall(node, walkChildren) {
      const call = registrationCall(node);
      const role = call && roles.roleOfCall(call);
      if (!role) {
        walkChildren();
        return;
      }
      const walk = () => {
        walkChildren();
        walkNamed(bySource.get(node));
      };
      if (role === "suite" || role === "test") {
        const isSuite = role === "suite";
        cleanupTracker.replayInside(
          {
            concurrent: callConcurrency(call, context),
            isSerial: isSuite && state.isSerialSuite(call),
            isSuite,
          },
          walk,
        );
        return;
      }
      walkSetup(state.setupKind(call), undefined, walk);
    },
  };

  function replay(items, walk) {
    for (const item of items) if (!reached.has(item)) walk(item);
  }
  const replayHook = (item) => walkSetup(item.kind, item.suiteKey, () => walkNamed(item));
  const replayCallback = (item) => {
    cleanupTracker.setReplaySuite(item.suiteKey, item.concurrent);
    walkNamed(item);
    cleanupTracker.clearReplaySuite();
  };

  depth.test = 1;
  const suites = new Set(
    callbacks
      .filter(({ call }) => roles.roleOfCall(call) === "suite")
      .map(({ declaration }) => declaration),
  );
  const standsAlone = (item) => !standsInAny(item, suites);
  replay(hooks.filter(standsAlone), replayHook);
  replay(callbacks.filter(standsAlone), replayCallback);
  // What stands in a named suite was read with that suite. This is what no suite reached.
  replay(hooks, replayHook);
  replay(callbacks, replayCallback);
  registryReports.flush();
}

module.exports = { replayPendingCallbacks };
