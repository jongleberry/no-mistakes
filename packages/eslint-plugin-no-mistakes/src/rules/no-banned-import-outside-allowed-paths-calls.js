"use strict";
const { ruleSuppression } = require("../rule-suppression");
const { logicalCall, memberPropertyName } = require("./module-mock-helpers");
const { hasBannedName } = require("./no-banned-import-outside-allowed-paths-config");
const { tagForExpression } = require("./no-banned-import-outside-allowed-paths-tags");

function createInvocationChecker(context, config, activeAliases) {
  const suppressed = ruleSuppression(context, "no-banned-import-outside-allowed-paths");
  function reportCall(node, module, name) {
    if (!suppressed(node))
      context.report({ node, messageId: "bannedImport", data: { module, name } });
  }

  // Shared by CallExpression and NewExpression: a banned capability is
  // just as reachable through `new BannedClient()` as through
  // `BannedClient()`, and both invocation forms resolve their callee the
  // same way.
  function checkInvocation(node) {
    const aliases = activeAliases();
    const direct = tagForExpression(node.callee, context, aliases, config);
    const invoked =
      !direct && logicalCall(node, (callee) => tagForExpression(callee, context, aliases, config));
    const tag = direct || (invoked && tagForExpression(invoked.callee, context, aliases, config));
    // Only an invocation uses the receiver's capability. A property read
    // must not tag the property itself as an alias of the import.
    if (
      !tag &&
      invoked?.callee?.type === "MemberExpression" &&
      memberPropertyName(invoked.callee)
    ) {
      const receiver = tagForExpression(invoked.callee.object, context, aliases, config);
      if (receiver?.kind === "direct") reportCall(node.callee, receiver.module, receiver.name);
      return;
    }
    if (tag?.kind === "direct") {
      reportCall(node.callee, tag.module, tag.name);
      return;
    }
    if (tag?.kind !== "object") return;
    for (const module of tag.modules) {
      if (hasBannedName(config, module, "default")) {
        reportCall(node.callee, module, "default");
        return;
      }
    }
  }

  return checkInvocation;
}
module.exports = { createInvocationChecker };
