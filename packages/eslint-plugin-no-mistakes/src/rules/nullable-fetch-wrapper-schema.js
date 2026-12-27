"use strict";

const optionsSchema = {
  type: "object",
  properties: {
    includePathPatterns: { type: "array", items: { type: "string" } },
    excludePathPatterns: { type: "array", items: { type: "string" } },
    getterCalleePatterns: { type: "array", items: { type: "string" } },
    requiredWrapperCallee: { type: "string" },
    nullableReturnTypeNames: { type: "array", items: { type: "string" } },
    inferNullableFromTopLevelEntityPath: { type: "boolean" },
    topLevelEntityPathPatterns: { type: "array", items: { type: "string" } },
    getterPathPatterns: { type: "array", items: { type: "string", minLength: 1 } },
    getterPathPatternsOnlyForInferred: { type: "boolean" },
    unanalyzable: { enum: ["finding", "ignore"] },
  },
  required: ["getterCalleePatterns", "requiredWrapperCallee"],
  additionalProperties: false,
};

module.exports = { optionsSchema };
