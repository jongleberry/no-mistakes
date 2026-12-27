"use strict";

const patterns = [
  "referenceNamePattern",
  "declarationNamePattern",
  "propertyNamePattern",
  "destructureNamePattern",
];
const strictRequired = [...patterns, "constructNamePattern"].map((key) => ({ required: [key] }));

const namesModule = { anyOf: [{ required: ["source"] }, { required: ["sourcePattern"] }] };

const targetSchema = {
  type: "object",
  properties: {
    source: { type: "string", minLength: 1 },
    sourcePattern: { type: "string", minLength: 1 },
    importedNamePattern: { type: "string", minLength: 1 },
    callNamePattern: { type: "string", minLength: 1 },
    discardedResultOnly: { type: "boolean" },
    constructNamePattern: { type: "string", minLength: 1 },
    constructArgumentCount: { type: "integer", minimum: 0 },
    ...Object.fromEntries(patterns.map((key) => [key, { type: "string", minLength: 1 }])),
    message: { type: "string", minLength: 1 },
    allImportDeclarations: { type: "boolean" },
    allowDynamicImports: { type: "boolean" },
    includeSubpaths: { type: "boolean" },
    includeTypeMembers: { type: "boolean" },
  },
  not: { required: ["source", "sourcePattern"] },
  anyOf: [
    { required: ["importedNamePattern"] },
    { required: ["callNamePattern"] },
    ...strictRequired,
  ],
  dependencies: {
    source: ["importedNamePattern"],
    sourcePattern: ["importedNamePattern"],
    allImportDeclarations: namesModule,
    allowDynamicImports: namesModule,
    includeSubpaths: namesModule,
    includeTypeMembers: ["propertyNamePattern"],
    constructArgumentCount: ["constructNamePattern"],
    discardedResultOnly: ["callNamePattern"],
  },
  additionalProperties: false,
};

const optionsSchema = {
  type: "object",
  properties: {
    includeTypeImports: { type: "boolean" },
    reportComputedSpecifiers: { type: "boolean" },
    targets: { type: "array", items: targetSchema, minItems: 1 },
  },
  additionalProperties: false,
};

module.exports = { optionsSchema, targetSchema };
