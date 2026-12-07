"use strict";

const fs = require("node:fs");

const TYPE_BASED_CODES = ["defined-by-type", "truthy-by-type", "discarded-locator"];
const VISITOR_KEYS = [
  "CallExpression",
  "ExpressionStatement",
  "Program:exit",
  "BlockStatement:exit",
  "SwitchCase:exit",
];
const OXLINT_NO_TYPE_SERVICES_NOTICE = `[no-mistakes/test-no-unfailable-assertion] Type-based checks (${TYPE_BASED_CODES.join(", ")}) are inactive under Oxlint because Oxlint does not expose TypeScript parser services to JS plugins (even with --type-aware). Run ESLint with parserOptions.projectService for type-based checks, or set those codes to "off" in severities to silence this notice.\n`;

function maybeNotifyMissingTypeServices(typeCtx, isEnabled, onMissingTypeServices) {
  if (!typeCtx && onMissingTypeServices && TYPE_BASED_CODES.some(isEnabled)) {
    onMissingTypeServices();
  }
}

function attachOxlintCreateOnce(ruleDef, createVisitor) {
  ruleDef.createOnce = (context) => {
    let warnedMissingTypeServices = false;
    let visitor = null;
    function notifyMissingTypeServices() {
      if (warnedMissingTypeServices) return;
      warnedMissingTypeServices = true;
      try {
        // Synchronous fd 2 write catches EPIPE/EBADF instead of emitting an unhandled stream error.
        fs.writeSync(2, OXLINT_NO_TYPE_SERVICES_NOTICE);
      } catch {
        // Best-effort notice; never fail linting if stderr is unavailable.
      }
    }
    return {
      ...Object.fromEntries(VISITOR_KEYS.map((key) => [key, (node) => visitor?.[key]?.(node)])),
      before() {
        visitor = null;
        visitor = createVisitor(context, notifyMissingTypeServices);
      },
      after() {
        visitor = null;
      },
    };
  };
  return ruleDef;
}

module.exports = { attachOxlintCreateOnce, maybeNotifyMissingTypeServices };
