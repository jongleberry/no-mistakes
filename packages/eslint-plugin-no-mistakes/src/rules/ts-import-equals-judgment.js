"use strict";

function reportImportEquals(node, report, renameMessageId) {
  const target = node.moduleReference;
  if (target.type !== "Identifier") {
    report(node, "unanalyzable");
    return;
  }
  if (node.id.name !== target.name) report(node, renameMessageId);
}

module.exports = { reportImportEquals };
