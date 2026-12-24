"use strict";

const { UNANALYZABLE_SCHEMA } = require("./rule-unanalyzable");

module.exports = {
  type: "problem",
  docs: { description: "disallow mutable module-scope test state", recommended: false },
  schema: [
    {
      type: "object",
      properties: {
        allowBeforeAllAssignments: { type: "boolean" },
        unanalyzable: UNANALYZABLE_SCHEMA,
      },
    },
  ],
  messages: {
    shared:
      "Shared mutable module-scope state between tests: use local variables inside each test instead.",
    unanalyzable: "Cannot tell whether {{subject}} is a test registration. Use a static import.",
  },
};
