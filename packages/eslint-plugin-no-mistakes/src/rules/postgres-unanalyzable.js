"use strict";

function unanalyzablePolicy(options) {
  const policy = options?.unanalyzable;
  return policy === "report" || policy === "ignore" ? policy : "advise";
}

function reportUnanalyzable(context, node, policy, messageId = "unanalyzable") {
  if (policy === "ignore" || !node) return;
  context.report({ node, messageId });
}

module.exports = {
  reportUnanalyzable,
  unanalyzablePolicy,
};
