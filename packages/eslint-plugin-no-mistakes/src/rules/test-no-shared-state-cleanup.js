"use strict";

function createCleanupTracker(options = {}) {
  const pathsBySuite = new Map();
  const suiteStack = [];
  const serialStack = [];
  const serialSuites = new Set();
  const pendingBeforeAll = new Map();
  const concurrentStack = [];
  let fileSerial = false;
  let activeSuiteKey, pendingBeforeAllKey, replaySuiteKey, replayConcurrent;
  let nextSuiteId = 0;
  const ao = options.allowBeforeAllAssignments;
  const sKinds = new Set(ao ? ["per-test", "before-once"] : ["per-test"]);

  function currentSuiteKey() {
    return replaySuiteKey ?? suiteStack.join("/");
  }

  // Cleared paths and assignment resets from hooks that run for this suite's tests.
  function cleanups(suiteKey) {
    return [...pathsBySuite].flatMap(([cleanupSuiteKey, paths]) =>
      !cleanupSuiteKey || suiteKey === cleanupSuiteKey || suiteKey.startsWith(`${cleanupSuiteKey}/`)
        ? [...paths]
        : [],
    );
  }

  function has(path, suiteKey) {
    return Boolean(path) && cleanups(suiteKey).includes(path);
  }

  function suiteIsSerial(suiteKey) {
    return [...serialSuites].some((serialKey) => {
      return suiteKey === serialKey || suiteKey.startsWith(`${serialKey}/`);
    });
  }

  function addPath(map, suiteKey, path) {
    const paths = map.get(suiteKey) ?? new Set();
    map.set(suiteKey, paths.add(path));
  }

  function promoteBeforeAll(suiteKey) {
    for (const [pendingSuiteKey, paths] of pendingBeforeAll) {
      if (suiteKey && pendingSuiteKey !== suiteKey && !pendingSuiteKey.startsWith(`${suiteKey}/`)) {
        continue;
      }
      for (const path of paths) addPath(pathsBySuite, pendingSuiteKey, path);
    }
  }

  return {
    beginSetup(kind, suiteKey = currentSuiteKey()) {
      const serialBeforeAll =
        kind === "before-once" &&
        (fileSerial || serialStack.includes(true) || suiteIsSerial(suiteKey));
      activeSuiteKey = sKinds.has(kind) || serialBeforeAll ? suiteKey : undefined;
      pendingBeforeAllKey =
        kind === "before-once" && activeSuiteKey === undefined ? suiteKey : undefined;
    },
    cleanups,
    clearReplaySuite() {
      replaySuiteKey = undefined;
    },
    currentSuiteKey,
    endSetup() {
      activeSuiteKey = undefined;
      pendingBeforeAllKey = undefined;
    },
    enterSuite(serial = false) {
      const key = String(nextSuiteId++);
      suiteStack.push(key);
      serialStack.push(serial);
      if (serial) serialSuites.add(currentSuiteKey());
    },
    // `concurrent` is null when the call does not say, so the suite around it decides.
    enterTest(concurrent) {
      concurrentStack.push(concurrent ?? concurrentStack.at(-1) ?? false);
    },
    exitTest() {
      concurrentStack.pop();
    },
    isConcurrent() {
      return replaySuiteKey === undefined ? concurrentStack.at(-1) : replayConcurrent;
    },
    exitSuite() {
      suiteStack.pop();
      serialStack.pop();
    },
    has,
    markCurrentSuiteSerial() {
      if (serialStack.length > 0) {
        serialStack[serialStack.length - 1] = true;
        const suiteKey = currentSuiteKey();
        serialSuites.add(suiteKey);
        promoteBeforeAll(suiteKey);
      } else {
        fileSerial = true;
        promoteBeforeAll();
      }
    },
    remember(path) {
      if (!path || activeSuiteKey === undefined) return;
      addPath(pathsBySuite, activeSuiteKey, path);
    },
    rememberPendingBeforeAll(path) {
      if (!path || pendingBeforeAllKey === undefined) return;
      addPath(pendingBeforeAll, pendingBeforeAllKey, path);
    },
    setReplaySuite(suiteKey, concurrent) {
      replaySuiteKey = suiteKey;
      replayConcurrent = concurrent;
    },
  };
}

module.exports = { createCleanupTracker };
