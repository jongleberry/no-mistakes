import type {
  NoObjectAssignErrorOptions,
  NoSequentialIndependentAwaitsOptions,
  PaginationNoExactLimitHasNextOptions,
} from "../src/index.js";
import pluginRequire = require("../src/index.js");

declare module "../src/index.js" {
  interface NoSequentialIndependentAwaitsOptions {
    consumerAugmentation?: boolean;
  }
}

export const pageFixture: pluginRequire.PlaywrightNoMetaChordOptions = {
  pageCallbackFixtures: ["withPage"],
};
export const errorAssignmentOptions: NoObjectAssignErrorOptions = {
  constructors: ["ServiceFailure"],
};
export const gate: pluginRequire.AwaitCalleeImport = { source: "./auth", imported: "requireAdmin" };
export const sequentialAwaitOptions: NoSequentialIndependentAwaitsOptions = {
  minRun: 4,
  ignoreCallees: [gate, "checkAccess"],
};
export const augmentedSequentialAwaitOptions: NoSequentialIndependentAwaitsOptions = {
  minRun: 2,
  ignoreCallees: [gate],
  consumerAugmentation: true,
};
export const invalidGate: NoSequentialIndependentAwaitsOptions = {
  // @ts-expect-error An import selector needs an exported name.
  ignoreCallees: [{ source: "./auth" }],
};
export const exactLimitPaginationOptions: PaginationNoExactLimitHasNextOptions = {
  names: ["nextPage"],
  bounds: ["pageSize", "options.limit"],
  rowProperties: ["rows"],
  literalFetchSizes: true,
  checkUnverifiedLengths: true,
};
export const perNamePagination: PaginationNoExactLimitHasNextOptions = {
  checkUnverifiedLengths: ["hasNext"],
  checkUnverifiedBindings: ["hasMore"],
};
export const scopedPagination: PaginationNoExactLimitHasNextOptions = {
  checkUnverifiedLengths: [
    { name: "hasNext", scope: "bindings" },
    { name: "hasMore", scope: "properties" },
  ],
};
export const invalidScopedPagination: PaginationNoExactLimitHasNextOptions = {
  // @ts-expect-error Unverified pagination scope is bindings or properties.
  checkUnverifiedLengths: [{ name: "hasMore", scope: "everywhere" }],
};
export const paginationScope: pluginRequire.PaginationUnverifiedLengthScope = "properties";
export const paginationTarget: pluginRequire.PaginationUnverifiedLengthTarget = {
  name: "hasMore",
  scope: paginationScope,
};
export const paginationLength: pluginRequire.PaginationUnverifiedLength = paginationTarget;
export const commonJsPaginationOptions: pluginRequire.PaginationNoExactLimitHasNextOptions = {};

// @ts-expect-error The await run threshold takes a number.
export const invalidAwaitThreshold: NoSequentialIndependentAwaitsOptions = { minRun: "4" };

export const memberPolicy: pluginRequire.RestrictedMemberReadsOptions = {
  members: ["unseal"],
  allowCalls: [
    {
      file: "bench.ts",
      member: "unseal",
      source: "ceramics",
      imported: "Kiln",
      local: "Kiln",
      constant: "MODE",
      value: 0,
    },
  ],
};
export const ownerPolicy: pluginRequire.RestrictedFactoryUsageOptions = {
  targets: [{ source: "weaving", factories: ["loom"], owners: ["studio.ts"] }],
};
export const jsxPolicy: pluginRequire.RestrictedJsxOptions = {
  targets: [
    { element: "main", message: "The layout owns <main>." },
    {
      element: "script",
      attribute: "type",
      value: "application/ld+json",
      message: "Use JsonLd.",
    },
    {
      source: "@acme/ui",
      imported: "Markdown",
      requiredProp: "lang",
      reportSpread: true,
      message: "Pass lang.",
    },
    { source: "@acme/legacy", imported: "OldField", message: "Use Field." },
  ],
};
export const invalidJsxBothSelectors: pluginRequire.RestrictedJsxOptions = {
  // @ts-expect-error Cannot specify both element and source/imported.
  targets: [{ element: "main", source: "@acme/ui", imported: "Main", message: "No." }],
};
export const invalidJsxReportSpread: pluginRequire.RestrictedJsxOptions = {
  // @ts-expect-error reportSpread requires requiredProp.
  targets: [{ element: "main", reportSpread: true, message: "No." }],
};
export const jsxPattern: pluginRequire.RestrictedJsxOptions = {
  targets: [{ sourcePattern: "**/markdown", imported: "Markdown", message: "No." }],
};
export const invalidJsxBothSources: pluginRequire.RestrictedJsxOptions = {
  // @ts-expect-error Cannot specify both source and sourcePattern.
  targets: [{ source: "@acme/ui", sourcePattern: "**", imported: "Main", message: "No." }],
};
export const serialPolicy: pluginRequire.NoEagerPromiseFanoutOptions = { functions: ["glaze"] };
export const asyncPatterns: pluginRequire.TestNoAsyncToThrowOptions = {
  asyncCallNamePatterns: ["send*"],
  asyncImportPatterns: [
    { sourceSpecifierPatterns: ["**/jobs"], calleeNamePatterns: ["enqueue*"] },
  ] satisfies pluginRequire.AsyncOperationImportPattern[],
};
