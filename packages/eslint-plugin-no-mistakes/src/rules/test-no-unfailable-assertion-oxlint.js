"use strict";

const { perFileVisitor } = require("./oxlint-visitor");
const fs = require("node:fs");

const TYPE_BASED_CODES = ["defined-by-type", "truthy-by-type", "discarded-locator"];
const OXLINT_NO_TYPE_SERVICES_NOTICE = `[no-mistakes/test-no-unfailable-assertion] Type-based checks (${TYPE_BASED_CODES.join(", ")}) are inactive under Oxlint because Oxlint does not expose TypeScript parser services to JS plugins (even with --type-aware). Run ESLint with parserOptions.projectService for type-based checks, or set those codes to "off" in severities to silence this notice.\n`;

function maybeNotifyMissingTypeServices(typeCtx, isEnabled, onMissingTypeServices) {
  if (!typeCtx && onMissingTypeServices && TYPE_BASED_CODES.some(isEnabled)) {
    onMissingTypeServices();
  }
}

function attachOxlintCreateOnce(ruleDef, createVisitor, createFileState) {
  ruleDef.createOnce = (context) => {
    let warnedMissingTypeServices = false;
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
    return perFileVisitor(Object.keys(createVisitor()), () =>
      createVisitor(context, createFileState(context, notifyMissingTypeServices)),
    );
  };
  return ruleDef;
}

module.exports = { attachOxlintCreateOnce, maybeNotifyMissingTypeServices };
