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
export const serialPolicy: pluginRequire.NoEagerPromiseFanoutOptions = { functions: ["glaze"] };
