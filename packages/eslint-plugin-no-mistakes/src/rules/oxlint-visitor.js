"use strict";

// Oxlint registers handlers once, before any file context is available.
function perFileVisitor(keys, create, cleanup) {
  let visitor;
  function after() {
    visitor = null;
    cleanup?.();
  }
  return {
    ...Object.fromEntries(keys.map((key) => [key, (node) => visitor?.[key]?.(node)])),
    before() {
      visitor = null;
      try {
        visitor = create();
        if (Object.keys(visitor).length === 0) {
          after();
          return false;
        }
      } catch (error) {
        after();
        throw error;
      }
    },
    after,
  };
}

module.exports = { perFileVisitor };
